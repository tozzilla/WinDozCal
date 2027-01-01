//! Formato orario lato backend (ADR 026): voce "Next event" del tray e testi delle notifiche.
//!
//! L'impostazione corrente (`Settings.time_format`) vive in un `RwLock` globale, come la lingua in
//! `i18n`: la imposta l'avvio e la aggiorna `update_settings`. `system` si risolve a ogni lettura
//! con il formato dell'ora breve di Windows; fuori da Windows vale 24 ore.

use std::sync::RwLock;

use chrono::{DateTime, FixedOffset};

/// Formato effettivo delle ore.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimeFormat {
    H12,
    H24,
}

impl TimeFormat {
    /// Valore del contratto (`system_time_format`).
    pub fn as_str(self) -> &'static str {
        match self {
            TimeFormat::H12 => "12h",
            TimeFormat::H24 => "24h",
        }
    }
}

/// Scelta corrente; `None` = `system`.
static CURRENT: RwLock<Option<TimeFormat>> = RwLock::new(None);

/// Scelta esplicita di `Settings.time_format`; `None` per `system`.
fn explicit(setting: &str) -> Option<TimeFormat> {
    match setting {
        "12h" => Some(TimeFormat::H12),
        "24h" => Some(TimeFormat::H24),
        _ => None,
    }
}

/// Imposta la scelta corrente (`Settings.time_format`).
pub fn set_current(setting: &str) {
    if let Ok(mut slot) = CURRENT.write() {
        *slot = explicit(setting);
    }
}

/// Formato effettivo corrente.
pub fn current() -> TimeFormat {
    let chosen = CURRENT.read().map(|slot| *slot).unwrap_or(None);
    chosen.unwrap_or_else(system)
}

/// Formato dell'ora breve di Windows; 24 ore se non si puo' leggere.
pub fn system() -> TimeFormat {
    system_pattern().map_or(TimeFormat::H24, |pattern| from_pattern(&pattern))
}

/// Ora nel formato richiesto: `9:30 AM` o `09:30`, uguale in tutte le lingue.
pub fn format_time(format: TimeFormat, time: DateTime<FixedOffset>) -> String {
    let pattern = match format {
        TimeFormat::H12 => "%-I:%M %p",
        TimeFormat::H24 => "%H:%M",
    };
    time.format(pattern).to_string()
}

/// Formato indicato da un modello di Windows (`h:mm tt`, `HH:mm`): conta la prima `h` o `H` fuori
/// dai testi tra apici singoli; 24 ore se manca.
fn from_pattern(pattern: &str) -> TimeFormat {
    let mut quoted = false;
    for c in pattern.chars() {
        match c {
            '\'' => quoted = !quoted,
            'h' if !quoted => return TimeFormat::H12,
            'H' if !quoted => return TimeFormat::H24,
            _ => {}
        }
    }
    TimeFormat::H24
}

/// Modello dell'ora breve dell'utente, comprese le sue personalizzazioni.
#[cfg(windows)]
fn system_pattern() -> Option<String> {
    use windows_sys::Win32::Globalization::{GetLocaleInfoEx, LOCALE_SSHORTTIME};

    // 80 caratteri, terminatore compreso: il massimo documentato per questo valore.
    let mut buffer = [0u16; 80];
    // SAFETY: il nome nullo indica la localizzazione predefinita dell'utente
    // (LOCALE_NAME_USER_DEFAULT); il buffer e' valido per la lunghezza passata.
    let written = unsafe {
        GetLocaleInfoEx(
            std::ptr::null(),
            LOCALE_SSHORTTIME,
            buffer.as_mut_ptr(),
            buffer.len() as i32,
        )
    };
    // `written` comprende il terminatore; 0 = errore.
    let len = usize::try_from(written).ok()?.checked_sub(1)?;
    Some(String::from_utf16_lossy(&buffer[..len]))
}

#[cfg(not(windows))]
fn system_pattern() -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pattern_detection_ignores_quoted_text() {
        for pattern in ["h:mm tt", "hh:mm tt", "tt h:mm", "'H' h:mm"] {
            assert_eq!(from_pattern(pattern), TimeFormat::H12, "{pattern}");
        }
        for pattern in ["HH:mm", "H.mm", "HH 'h' mm", "'h' HH:mm", "", "'h'"] {
            assert_eq!(from_pattern(pattern), TimeFormat::H24, "{pattern}");
        }
    }

    #[test]
    fn times_are_formatted_in_both_formats() {
        let at = |time: &str| {
            DateTime::parse_from_rfc3339(&format!("2026-10-07T{time}:00+02:00")).unwrap()
        };
        for (time, h12) in [
            ("00:00", "12:00 AM"),
            ("09:30", "9:30 AM"),
            ("12:00", "12:00 PM"),
            ("21:05", "9:05 PM"),
        ] {
            assert_eq!(format_time(TimeFormat::H12, at(time)), h12);
            assert_eq!(format_time(TimeFormat::H24, at(time)), time);
        }
    }

    #[test]
    fn only_explicit_settings_override_the_system() {
        assert_eq!(explicit("12h"), Some(TimeFormat::H12));
        assert_eq!(explicit("24h"), Some(TimeFormat::H24));
        assert_eq!(explicit("system"), None);
    }

    #[cfg(windows)]
    #[test]
    fn windows_short_time_pattern_is_readable() {
        let pattern = system_pattern().expect("short time pattern");
        assert!(pattern.contains(['h', 'H']), "{pattern}");
    }
}
