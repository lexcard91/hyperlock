use std::error::Error;
use std::fs::{self, File};
use std::io::{BufWriter, Cursor};
use std::path::{Path, PathBuf};

enum IconSource {
    Svg(usvg::Tree),
    Raster(tiny_skia::Pixmap),
}

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo:rerun-if-changed=assets/icon.svg");
    println!("cargo:rerun-if-changed=assets/tray.svg");
    println!("cargo:rerun-if-env-changed=HYPERLOCK_EXPORT_ASSETS_DIR");

    let out_dir = PathBuf::from(std::env::var("OUT_DIR")?);
    let icon_svg_path = Path::new("assets/icon.svg");
    let tray_svg_path = Path::new("assets/tray.svg");

    let main_bytes = fs::read(icon_svg_path)?;
    let main_src = load_icon_source(&main_bytes)?;

    let tray_src = if tray_svg_path.exists() {
        let tray_bytes = fs::read(tray_svg_path)?;
        Some(load_icon_source(&tray_bytes)?)
    } else {
        None
    };

    // 1. Multi-resolution Windows ICO (16, 24, 32, 48, 64, 128, 256 px)
    let ico_path = out_dir.join("hyperlock.ico");
    write_multi_res_ico(&main_src, &[16, 24, 32, 48, 64, 128, 256], &ico_path)?;

    // 2. Window icon raw RGBA (64x64) and Configurator About icon (80x80 bicubic)
    let window_rgba = render_square_rgba(&main_src, 64)?;
    fs::write(out_dir.join("window_icon_64.rgba"), window_rgba)?;

    let about_rgba = render_square_rgba(&main_src, 80)?;
    fs::write(out_dir.join("about_icon_80.rgba"), about_rgba)?;

    // 3. System tray icon raw RGBA (32x32 and HiDPI 64x64) from tray.svg if present, else icon.svg
    let tray_source = tray_src.as_ref().unwrap_or(&main_src);
    let tray_rgba_32 = render_square_rgba(tray_source, 32)?;
    fs::write(out_dir.join("tray_icon_32.rgba"), tray_rgba_32)?;
    let tray_rgba_64 = render_square_rgba(tray_source, 64)?;
    fs::write(out_dir.join("tray_icon_64.rgba"), tray_rgba_64)?;

    // 4. High-res PNGs (256x256, 512x512) and macOS ICNS (16, 32, 64, 128, 256, 512 px)
    let png_256_path = out_dir.join("icon_256.png");
    let png_256 = render_square_rgba(&main_src, 256)?;
    write_rgba_png(&png_256_path, 256, &png_256)?;

    let png_512_path = out_dir.join("icon_512.png");
    let png_512 = render_square_rgba(&main_src, 512)?;
    write_rgba_png(&png_512_path, 512, &png_512)?;

    let icns_path = out_dir.join("hyperlock.icns");
    write_icns(&main_src, &icns_path)?;

    // Export generated icons when CI requests a deterministic packaging directory.
    if let Some(export_raw) = std::env::var_os("HYPERLOCK_EXPORT_ASSETS_DIR") {
        if !export_raw.is_empty() {
            let export_dir = PathBuf::from(export_raw);
            fs::create_dir_all(&export_dir)?;
            fs::copy(&ico_path, export_dir.join("hyperlock.ico"))?;
            fs::copy(&png_256_path, export_dir.join("icon_256.png"))?;
            fs::copy(&png_512_path, export_dir.join("icon_512.png"))?;
            fs::copy(&icns_path, export_dir.join("hyperlock.icns"))?;
        }
    }

    // Embed Windows executable icon and VS_VERSION_INFO metadata when targeting Windows.
    #[cfg(target_os = "windows")]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let version = env!("CARGO_PKG_VERSION");
        let mut res = winresource::WindowsResource::new();
        res.set_icon(&ico_path.to_string_lossy());
        res.set("ProductName", "Hyperlock");
        res.set("FileDescription", "Hyperlock Focus Timer & Blocking Engine");
        res.set("CompanyName", "Hyperlock Open Source");
        res.set("OriginalFilename", "hyperlock.exe");
        res.set("InternalName", "hyperlock");
        res.set("LegalCopyright", "Copyright (c) Hyperlock Contributors");
        res.set("ProductVersion", version);
        res.set("FileVersion", version);
        res.compile()?;
    }

    Ok(())
}

fn load_icon_source(bytes: &[u8]) -> Result<IconSource, Box<dyn Error>> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        let mut decoder = png::Decoder::new(Cursor::new(bytes));
        decoder.set_transformations(
            png::Transformations::EXPAND
                | png::Transformations::STRIP_16
                | png::Transformations::ALPHA,
        );
        let mut reader = decoder.read_info()?;
        let mut img_buf = vec![0u8; reader.output_buffer_size()];
        let info = reader.next_frame(&mut img_buf)?;
        let raw = &img_buf[..info.buffer_size()];

        let rgba = match info.color_type {
            png::ColorType::Rgba => raw.to_vec(),
            png::ColorType::Rgb => {
                let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
                for chunk in raw.chunks_exact(3) {
                    out.extend_from_slice(&[chunk[0], chunk[1], chunk[2], 255]);
                }
                out
            }
            png::ColorType::GrayscaleAlpha => {
                let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
                for chunk in raw.chunks_exact(2) {
                    out.extend_from_slice(&[chunk[0], chunk[0], chunk[0], chunk[1]]);
                }
                out
            }
            png::ColorType::Grayscale => {
                let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
                for &g in raw {
                    out.extend_from_slice(&[g, g, g, 255]);
                }
                out
            }
            png::ColorType::Indexed => {
                return Err("unexpected indexed PNG after EXPAND transform".into());
            }
        };

        let mut premul = Vec::with_capacity(rgba.len());
        for px in rgba.chunks_exact(4) {
            let p = tiny_skia::ColorU8::from_rgba(px[0], px[1], px[2], px[3]).premultiply();
            premul.extend_from_slice(&[p.red(), p.green(), p.blue(), p.alpha()]);
        }
        let size =
            tiny_skia::IntSize::from_wh(info.width, info.height).ok_or("invalid PNG dimensions")?;
        let pixmap = tiny_skia::Pixmap::from_vec(premul, size)
            .ok_or("failed to build Pixmap from decoded PNG")?;
        Ok(IconSource::Raster(pixmap))
    } else {
        let opt = usvg::Options::default();
        let tree = usvg::Tree::from_data(bytes, &opt)?;
        Ok(IconSource::Svg(tree))
    }
}

fn render_square_rgba(source: &IconSource, target_px: u32) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut pixmap = tiny_skia::Pixmap::new(target_px, target_px)
        .ok_or("failed to allocate square target Pixmap")?;

    match source {
        IconSource::Svg(tree) => {
            let src_size = tree.size();
            let scale = (target_px as f32 / src_size.width().max(1.0))
                .min(target_px as f32 / src_size.height().max(1.0));
            let dx = (target_px as f32 - src_size.width() * scale) * 0.5;
            let dy = (target_px as f32 - src_size.height() * scale) * 0.5;
            let transform = tiny_skia::Transform::from_scale(scale, scale).post_translate(dx, dy);
            resvg::render(tree, transform, &mut pixmap.as_mut());
        }
        IconSource::Raster(src) => {
            let src_w = src.width().max(1) as f32;
            let src_h = src.height().max(1) as f32;
            let scale = (target_px as f32 / src_w).min(target_px as f32 / src_h);
            let dx = (target_px as f32 - src_w * scale) * 0.5;
            let dy = (target_px as f32 - src_h * scale) * 0.5;
            let transform = tiny_skia::Transform::from_scale(scale, scale).post_translate(dx, dy);
            let paint = tiny_skia::PixmapPaint {
                quality: tiny_skia::FilterQuality::Bicubic,
                ..tiny_skia::PixmapPaint::default()
            };
            pixmap.draw_pixmap(0, 0, src.as_ref(), &paint, transform, None);
        }
    }

    let mut straight = Vec::with_capacity((target_px * target_px * 4) as usize);
    for px in pixmap.pixels() {
        let c = px.demultiply();
        straight.extend_from_slice(&[c.red(), c.green(), c.blue(), c.alpha()]);
    }
    Ok(straight)
}

fn write_multi_res_ico(
    source: &IconSource,
    sizes: &[u32],
    dest: &Path,
) -> Result<(), Box<dyn Error>> {
    let mut icon_dir = ico::IconDir::new(ico::ResourceType::Icon);
    for &size in sizes {
        let rgba = render_square_rgba(source, size)?;
        let image = ico::IconImage::from_rgba_data(size, size, rgba);
        icon_dir.add_entry(ico::IconDirEntry::encode(&image)?);
    }
    let file = File::create(dest)?;
    icon_dir.write(BufWriter::new(file))?;
    Ok(())
}

fn write_rgba_png(dest: &Path, size: u32, rgba: &[u8]) -> Result<(), Box<dyn Error>> {
    let file = File::create(dest)?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), size, size);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(rgba)?;
    Ok(())
}

fn write_icns(source: &IconSource, dest: &Path) -> Result<(), Box<dyn Error>> {
    let mut family = icns::IconFamily::new();
    let mappings: &[(u32, icns::IconType)] = &[
        (16, icns::IconType::RGBA32_16x16),
        (32, icns::IconType::RGBA32_32x32),
        (64, icns::IconType::RGBA32_64x64),
        (128, icns::IconType::RGBA32_128x128),
        (256, icns::IconType::RGBA32_256x256),
        (512, icns::IconType::RGBA32_512x512),
    ];

    for &(size, icon_type) in mappings {
        let rgba = render_square_rgba(source, size)?;
        let img = icns::Image::from_data(icns::PixelFormat::RGBA, size, size, rgba)?;
        family.add_icon_with_type(&img, icon_type)?;
    }

    let file = File::create(dest)?;
    family.write(BufWriter::new(file))?;
    Ok(())
}
