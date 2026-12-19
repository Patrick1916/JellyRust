fn main() {
    let config = slint_build::CompilerConfiguration::new().with_style("fluent-dark".into());
    slint_build::compile_with_config("ui/app.slint", config)
        .expect("Slint-Oberfläche konnte nicht übersetzt werden");

    #[cfg(windows)]
    {
        // Kein Konsolenfenster neben der App, Programmname in den Dateieigenschaften.
        let mut res = winresource::WindowsResource::new();
        res.set("ProductName", "JellyRust");
        res.set("FileDescription", "JellyRust – Jellyfin-Player");
        res.set_icon("../assets/jellyrust.ico");
        // Ohne Ressource fehlt das Symbol an exe, Verknüpfungen und Taskleiste:
        // lieber den Build abbrechen als stillschweigend ohne Symbol ausliefern.
        res.compile()
            .expect("Windows-Ressourcen (Symbol, Dateiinfo) konnten nicht eingebettet werden");
    }
}
