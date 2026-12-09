use iced::widget::svg;
use iced::{Color, Element, Length};

use crate::app::Message;

#[derive(Debug, Clone, Copy)]
pub enum IconKind {
    StopSquare,
    SkipForward,
    Pin,
    PinOff,
    Settings,
    ShieldAlert,
    Lock,
    ShieldCheck,
    Plus,
    RotateCcw,
    X,
    Clock,
    Shield,
    Palette,
    Info,
    RefreshCw,
    Download,
    Upload,
    FolderOpen,
    ExternalLink,
    Coffee,
    Volume2,
    Check,
    Plug,
    Trash2,
    Pencil,
    ChevronDown,
    ChevronRight,
}

const SVG_STOP_SQUARE: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="2.0" stroke-linecap="round" stroke-linejoin="round"><rect x="4.5" y="4.5" width="15" height="15" rx="3"/></svg>"##;

const SVG_SKIP_FORWARD: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="2.0" stroke-linecap="round" stroke-linejoin="round"><polygon points="5 4 15 12 5 20 5 4"/><line x1="19" y1="5" x2="19" y2="19"/></svg>"##;

const SVG_PIN: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="2.0" stroke-linecap="round" stroke-linejoin="round"><path d="M12 17v5"/><path d="M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z"/></svg>"##;

const SVG_PIN_SOLID: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="#FFFFFF" d="M9 2.5a2 2 0 0 0-1.41 3.41l.41.41v3.84l-2.34 1.56A1.5 1.5 0 0 0 5 13v2a1 1 0 0 0 1 1h5v5a1 1 0 1 0 2 0v-5h5a1 1 0 0 0 1-1v-2a1.5 1.5 0 0 0-.66-1.28L16 10.16V6.32l.41-.41A2 2 0 0 0 15 2.5H9Z"/></svg>"##;

const SVG_PIN_OFF: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="2.0" stroke-linecap="round" stroke-linejoin="round"><path d="M12 17v5"/><path d="M15 9.34V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H7.89"/><path d="m2 2 20 20"/><path d="M9 9v1.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h11"/></svg>"##;

const SVG_SETTINGS: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="2.0" stroke-linecap="round" stroke-linejoin="round"><path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z"/><circle cx="12" cy="12" r="3"/></svg>"##;

const SVG_SETTINGS_SOLID: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="#FFFFFF" fill-rule="evenodd" clip-rule="evenodd" d="M10.4 2.3a1.5 1.5 0 0 1 1.48-1.3h.24a1.5 1.5 0 0 1 1.48 1.3l.18 1.18a7.9 7.9 0 0 1 1.8.74l.95-.7a1.5 1.5 0 0 1 1.96.15l.17.17a1.5 1.5 0 0 1 .15 1.96l-.7.95c.31.56.56 1.16.74 1.8l1.18.18a1.5 1.5 0 0 1 1.3 1.48v.24a1.5 1.5 0 0 1-1.3 1.48l-1.18.18a7.9 7.9 0 0 1-.74 1.8l.7.95a1.5 1.5 0 0 1-.15 1.96l-.17.17a1.5 1.5 0 0 1-1.96.15l-.95-.7a7.9 7.9 0 0 1-1.8.74l-.18 1.18a1.5 1.5 0 0 1-1.48 1.3h-.24a1.5 1.5 0 0 1-1.48-1.3l-.18-1.18a7.9 7.9 0 0 1-1.8-.74l-.95.7a1.5 1.5 0 0 1-1.96-.15l-.17-.17a1.5 1.5 0 0 1-.15-1.96l.7-.95a7.9 7.9 0 0 1-.74-1.8l-1.18-.18a1.5 1.5 0 0 1-1.3-1.48v-.24a1.5 1.5 0 0 1 1.3-1.48l1.18-.18c.18-.64.43-1.24.74-1.8l-.7-.95a1.5 1.5 0 0 1 .15-1.96l.17-.17a1.5 1.5 0 0 1 1.96-.15l.95.7c.56-.31 1.16-.56 1.8-.74l.18-1.18ZM12 8.75a3.25 3.25 0 1 0 0 6.5 3.25 3.25 0 0 0 0-6.5Z"/></svg>"##;

const SVG_SHIELD_ALERT: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="2.0" stroke-linecap="round" stroke-linejoin="round"><path d="M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z"/><path d="M12 8v4"/><path d="M12 16h.01"/></svg>"##;

const SVG_SHIELD_ALERT_SOLID: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="#FFFFFF" fill-rule="evenodd" clip-rule="evenodd" d="M12 2.2c.3 0 .6.09.85.26C14.7 3.74 17.2 4.8 19.5 4.8a1.2 1.2 0 0 1 1.2 1.2v6.8c0 5.15-3.62 8-8.17 9.5a1.65 1.65 0 0 1-1.06 0C6.92 20.8 3.3 17.95 3.3 12.8V6a1.2 1.2 0 0 1 1.2-1.2c2.3 0 4.8-1.06 6.65-2.34.25-.17.55-.26.85-.26ZM11 7.5a1 1 0 1 1 2 0V12a1 1 0 1 1-2 0V7.5Zm1 7a1.2 1.2 0 1 0 0 2.4 1.2 1.2 0 0 0 0-2.4Z"/></svg>"##;

const SVG_LOCK: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="2.0" stroke-linecap="round" stroke-linejoin="round"><rect width="18" height="11" x="3" y="11" rx="2" ry="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/></svg>"##;

const SVG_LOCK_SOLID: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="#FFFFFF" fill-rule="evenodd" clip-rule="evenodd" d="M7 10V7a5 5 0 0 1 10 0v3h1a2 2 0 0 1 2 2v7a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2v-7a2 2 0 0 1 2-2h1Zm2-3a3 3 0 1 1 6 0v3H9V7Z"/></svg>"##;

const SVG_SHIELD_CHECK: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="2.0" stroke-linecap="round" stroke-linejoin="round"><path d="M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z"/><path d="m9 12 2 2 4-4"/></svg>"##;

const SVG_SHIELD_CHECK_SOLID: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="#FFFFFF" fill-rule="evenodd" clip-rule="evenodd" d="M12 2.2c.3 0 .6.09.85.26C14.7 3.74 17.2 4.8 19.5 4.8a1.2 1.2 0 0 1 1.2 1.2v6.8c0 5.15-3.62 8-8.17 9.5a1.65 1.65 0 0 1-1.06 0C6.92 20.8 3.3 17.95 3.3 12.8V6a1.2 1.2 0 0 1 1.2-1.2c2.3 0 4.8-1.06 6.65-2.34.25-.17.55-.26.85-.26Zm3.7 7.1a1 1 0 0 0-1.4 0L10.8 12.8l-1.3-1.3a1 1 0 1 0-1.4 1.4l2 2a1 1 0 0 0 1.4 0l4.2-4.2a1 1 0 0 0 0-1.4Z"/></svg>"##;

const SVG_PLUS: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="2.0" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12h14"/><path d="M12 5v14"/></svg>"##;

const SVG_ROTATE_CCW: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="2.0" stroke-linecap="round" stroke-linejoin="round"><path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/></svg>"##;

const SVG_X: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="2.0" stroke-linecap="round" stroke-linejoin="round"><path d="M18 6 6 18"/><path d="m6 6 12 12"/></svg>"##;

const SVG_CLOCK: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="2.0" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><polyline points="12 6 12 12 16 14"/></svg>"##;

const SVG_CLOCK_SOLID: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="#FFFFFF" fill-rule="evenodd" clip-rule="evenodd" d="M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20Zm1 4.75a1 1 0 1 0-2 0V12c0 .33.16.64.44.83l3.2 2.13a1 1 0 1 0 1.11-1.66L13 11.46V6.75Z"/></svg>"##;

const SVG_SHIELD: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="2.0" stroke-linecap="round" stroke-linejoin="round"><path d="M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z"/></svg>"##;

const SVG_SHIELD_SOLID: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="#FFFFFF" d="M12 2.2c.3 0 .6.09.85.26C14.7 3.74 17.2 4.8 19.5 4.8a1.2 1.2 0 0 1 1.2 1.2v6.8c0 5.15-3.62 8-8.17 9.5a1.65 1.65 0 0 1-1.06 0C6.92 20.8 3.3 17.95 3.3 12.8V6a1.2 1.2 0 0 1 1.2-1.2c2.3 0 4.8-1.06 6.65-2.34.25-.17.55-.26.85-.26Z"/></svg>"##;

const SVG_PALETTE: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="2.0" stroke-linecap="round" stroke-linejoin="round"><circle cx="13.5" cy="6.5" r=".6" fill="#FFFFFF"/><circle cx="17.5" cy="10.5" r=".6" fill="#FFFFFF"/><circle cx="8.5" cy="7.5" r=".6" fill="#FFFFFF"/><circle cx="6.5" cy="12.5" r=".6" fill="#FFFFFF"/><path d="M12 2C6.5 2 2 6.5 2 12s4.5 10 10 10c.926 0 1.648-.746 1.648-1.688 0-.437-.18-.835-.437-1.125-.29-.289-.438-.652-.438-1.125a1.64 1.64 0 0 1 1.668-1.668h1.996c3.051 0 5.555-2.503 5.555-5.554C21.965 6.012 17.461 2 12 2z"/></svg>"##;

const SVG_PALETTE_SOLID: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="#FFFFFF" fill-rule="evenodd" clip-rule="evenodd" d="M12 2C6.48 2 2 6.48 2 12s4.48 10 10 10c1.05 0 1.85-.84 1.85-1.88 0-.47-.19-.9-.48-1.22-.28-.3-.45-.68-.45-1.12 0-.96.78-1.74 1.74-1.74h2.06c3.05 0 5.28-2.35 5.28-5.38C22 5.95 17.52 2 12 2ZM7.5 11.5a1.25 1.25 0 1 1 0-2.5 1.25 1.25 0 0 1 0 2.5Zm2.5-4a1.25 1.25 0 1 1 0-2.5 1.25 1.25 0 0 1 0 2.5Zm4.5 0a1.25 1.25 0 1 1 0-2.5 1.25 1.25 0 0 1 0 2.5Zm3 3.5a1.25 1.25 0 1 1 0-2.5 1.25 1.25 0 0 1 0 2.5Z"/></svg>"##;

const SVG_INFO: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="2.0" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><path d="M12 16v-4"/><path d="M12 8h.01"/></svg>"##;

const SVG_INFO_SOLID: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="#FFFFFF" fill-rule="evenodd" clip-rule="evenodd" d="M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20Zm0 5.2a1.2 1.2 0 1 0 0 2.4 1.2 1.2 0 0 0 0-2.4Zm-1 4.3a1 1 0 1 1 2 0v5a1 1 0 1 1-2 0v-5Z"/></svg>"##;

const SVG_REFRESH_CW: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="2.0" stroke-linecap="round" stroke-linejoin="round"><path d="M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8"/><path d="M21 3v5h-5"/><path d="M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16"/><path d="M8 16H3v5"/></svg>"##;

const SVG_DOWNLOAD: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="2.0" stroke-linecap="round" stroke-linejoin="round"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" y1="15" x2="12" y2="3"/></svg>"##;

const SVG_UPLOAD: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="2.0" stroke-linecap="round" stroke-linejoin="round"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="17 8 12 3 7 8"/><line x1="12" y1="3" x2="12" y2="15"/></svg>"##;

const SVG_FOLDER_OPEN: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="2.0" stroke-linecap="round" stroke-linejoin="round"><path d="m6 14 1.5-2.9A2 2 0 0 1 9.24 10H20a2 2 0 0 1 1.94 2.5l-1.54 6a2 2 0 0 1-1.95 1.5H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h3.9a2 2 0 0 1 1.69.9l.81 1.2a2 2 0 0 0 1.67.9H18a2 2 0 0 1 2 2v2"/></svg>"##;

const SVG_EXTERNAL_LINK: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="2.0" stroke-linecap="round" stroke-linejoin="round"><path d="M15 3h6v6"/><path d="M10 14 21 3"/><path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"/></svg>"##;

const SVG_COFFEE: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="2.0" stroke-linecap="round" stroke-linejoin="round"><path d="M10 2v2"/><path d="M14 2v2"/><path d="M16 8a1 1 0 0 1 1 1v8a4 4 0 0 1-4 4H7a4 4 0 0 1-4-4V9a1 1 0 0 1 1-1h14a4 4 0 1 1 0 8h-1"/><path d="M6 2v2"/></svg>"##;

const SVG_COFFEE_SOLID: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="#FFFFFF" fill-rule="evenodd" clip-rule="evenodd" d="M6 2a1 1 0 0 1 1 1v2a1 1 0 1 1-2 0V3a1 1 0 0 1 1-1Zm4 0a1 1 0 0 1 1 1v2a1 1 0 1 1-2 0V3a1 1 0 0 1 1-1Zm4 0a1 1 0 0 1 1 1v2a1 1 0 1 1-2 0V3a1 1 0 0 1 1-1ZM4 8h14a4 4 0 0 1 0 8h-1.1A5 5 0 0 1 12 21H8a5 5 0 0 1-5-5V9a1 1 0 0 1 1-1Zm13 2v4h1a2 2 0 1 0 0-4h-1Z"/></svg>"##;

const SVG_VOLUME_2: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="2.0" stroke-linecap="round" stroke-linejoin="round"><polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/><path d="M15.54 8.46a5 5 0 0 1 0 7.07"/><path d="M19.07 4.93a10 10 0 0 1 0 14.14"/></svg>"##;

const SVG_CHECK: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><polyline points="20 6 9 17 4 12"/></svg>"##;

const SVG_PLUG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="2.0" stroke-linecap="round" stroke-linejoin="round"><path d="M12 22v-5"/><path d="M9 8V2"/><path d="M15 8V2"/><path d="M18 8v5a4 4 0 0 1-4 4h-4a4 4 0 0 1-4-4V8Z"/></svg>"##;

const SVG_PLUG_SOLID: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="#FFFFFF" d="M9 2a1 1 0 0 1 1 1v4h4V3a1 1 0 1 1 2 0v4h1.5a1 1 0 0 1 1 1v4.5a5.5 5.5 0 0 1-4.5 5.41V21a1 1 0 1 1-2 0v-3.09A5.5 5.5 0 0 1 6.5 12.5V8a1 1 0 0 1 1-1H9V3a1 1 0 0 1 1-1Z"/></svg>"##;

const SVG_TRASH_2: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="2.0" stroke-linecap="round" stroke-linejoin="round"><path d="M3 6h18"/><path d="M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6"/><path d="M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2"/><line x1="10" x2="10" y1="11" y2="17"/><line x1="14" x2="14" y1="11" y2="17"/></svg>"##;

const SVG_PENCIL: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="2.0" stroke-linecap="round" stroke-linejoin="round"><path d="M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497z"/><path d="m15 5 4 4"/></svg>"##;

const SVG_CHEVRON_DOWN: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="2.0" stroke-linecap="round" stroke-linejoin="round"><path d="m6 9 6 6 6-6"/></svg>"##;

const SVG_CHEVRON_RIGHT: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="2.0" stroke-linecap="round" stroke-linejoin="round"><path d="m9 18 6-6-6-6"/></svg>"##;

fn icon_bytes(kind: IconKind, filled: bool) -> &'static [u8] {
    if filled {
        match kind {
            IconKind::Pin => return SVG_PIN_SOLID,
            IconKind::Settings => return SVG_SETTINGS_SOLID,
            IconKind::ShieldAlert => return SVG_SHIELD_ALERT_SOLID,
            IconKind::Lock => return SVG_LOCK_SOLID,
            IconKind::ShieldCheck => return SVG_SHIELD_CHECK_SOLID,
            IconKind::Clock => return SVG_CLOCK_SOLID,
            IconKind::Shield => return SVG_SHIELD_SOLID,
            IconKind::Palette => return SVG_PALETTE_SOLID,
            IconKind::Info => return SVG_INFO_SOLID,
            IconKind::Coffee => return SVG_COFFEE_SOLID,
            IconKind::Plug => return SVG_PLUG_SOLID,
            _ => {}
        }
    }
    match kind {
        IconKind::StopSquare => SVG_STOP_SQUARE,
        IconKind::SkipForward => SVG_SKIP_FORWARD,
        IconKind::Pin => SVG_PIN,
        IconKind::PinOff => SVG_PIN_OFF,
        IconKind::Settings => SVG_SETTINGS,
        IconKind::ShieldAlert => SVG_SHIELD_ALERT,
        IconKind::Lock => SVG_LOCK,
        IconKind::ShieldCheck => SVG_SHIELD_CHECK,
        IconKind::Plus => SVG_PLUS,
        IconKind::RotateCcw => SVG_ROTATE_CCW,
        IconKind::X => SVG_X,
        IconKind::Clock => SVG_CLOCK,
        IconKind::Shield => SVG_SHIELD,
        IconKind::Palette => SVG_PALETTE,
        IconKind::Info => SVG_INFO,
        IconKind::RefreshCw => SVG_REFRESH_CW,
        IconKind::Download => SVG_DOWNLOAD,
        IconKind::Upload => SVG_UPLOAD,
        IconKind::FolderOpen => SVG_FOLDER_OPEN,
        IconKind::ExternalLink => SVG_EXTERNAL_LINK,
        IconKind::Coffee => SVG_COFFEE,
        IconKind::Volume2 => SVG_VOLUME_2,
        IconKind::Check => SVG_CHECK,
        IconKind::Plug => SVG_PLUG,
        IconKind::Trash2 => SVG_TRASH_2,
        IconKind::Pencil => SVG_PENCIL,
        IconKind::ChevronDown => SVG_CHEVRON_DOWN,
        IconKind::ChevronRight => SVG_CHEVRON_RIGHT,
    }
}

/// Hybrid icon helper: crisp 2.0px stroke at rest, Solid filled when `filled == true`.
pub fn icon<'a>(kind: IconKind, filled: bool, color: Color, size: f32) -> Element<'a, Message> {
    svg(svg::Handle::from_memory(icon_bytes(kind, filled)))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(move |_theme, _status| svg::Style { color: Some(color) })
        .into()
}

pub fn lucide<'a>(kind: IconKind, color: Color, size: f32) -> Element<'a, Message> {
    icon(kind, false, color, size)
}
