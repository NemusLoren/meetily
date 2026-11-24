//! Aggiornamenti: il controllo, il download e l'installazione li fa il plugin ufficiale
//! `tauri-plugin-updater` (firma verificata con la chiave pubblica nella configurazione).
//! Qui resta solo l'apertura della pagina di download, come ripiego se l'installazione automatica non riesce.
//!
//! La richiesta di controllo contiene solo il numero di versione e il tipo di computer: nessun dato
//! delle sedute. L'indirizzo è fisso (GitHub Releases) e non può essere scelto dal frontend.

const RELEASES_PAGE: &str = "https://github.com/NemusLoren/meetily/releases/latest";

/// Apre nel browser la pagina di download. L'indirizzo è fisso.
#[tauri::command]
pub async fn updates_open_download_page() -> Result<(), String> {
    open::that(RELEASES_PAGE).map_err(|e| {
        log::warn!("Impossibile aprire la pagina di download: {e}");
        "OPEN_FAILED".to_string()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn download_page_points_to_the_project_releases() {
        assert!(RELEASES_PAGE.starts_with("https://github.com/NemusLoren/meetily/"));
    }
}
