use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use tauri::{Emitter, Manager};

fn extract_pdf_paths_from_args(args: &[String]) -> Vec<String> {
    let mut paths = Vec::new();
    for arg in args.iter().skip(1) {
        let cleaned = arg.trim_matches('"').trim_start_matches(r"\\?\").to_string();
        if cleaned.to_lowercase().ends_with(".pdf") && Path::new(&cleaned).exists() {
            if !paths.iter().any(|p: &String| p.eq_ignore_ascii_case(&cleaned)) {
                paths.push(cleaned);
            }
        }
    }
    paths
}

#[tauri::command]
fn read_pdf_bytes(path: String) -> Result<Vec<u8>, String> {
    fs::read(&path).map_err(|e| format!("No se pudo leer el archivo PDF ({}): {}", path, e))
}

#[tauri::command]
fn write_pdf_bytes(path: String, bytes: Vec<u8>) -> Result<(), String> {
    fs::write(&path, bytes)
        .map_err(|e| format!("No se pudo guardar el archivo PDF ({}): {}", path, e))
}

#[tauri::command]
fn write_export_bytes(path: String, bytes: Vec<u8>) -> Result<(), String> {
    let lower = path.trim().to_lowercase();
    let allowed = [
        ".pdf", ".docx", ".csv", ".zip", ".png", ".jpg", ".jpeg", ".txt", ".json",
    ];
    if !allowed.iter().any(|ext| lower.ends_with(ext)) {
        return Err("Extensión de exportación no permitida por seguridad.".to_string());
    }
    fs::write(&path, bytes)
        .map_err(|e| format!("No se pudo guardar el archivo exportado ({}): {}", path, e))
}

#[tauri::command]
fn get_startup_pdf_path() -> Option<String> {
    let args: Vec<String> = std::env::args().collect();
    extract_pdf_paths_from_args(&args).into_iter().next()
}

#[tauri::command]
fn get_startup_pdf_paths() -> Vec<String> {
    let args: Vec<String> = std::env::args().collect();
    extract_pdf_paths_from_args(&args)
}

#[tauri::command]
fn set_window_title(app: tauri::AppHandle, title: String) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("main") {
        window
            .set_title(&title)
            .map_err(|e| format!("No se pudo actualizar el título de la ventana: {}", e))?;
    }
    Ok(())
}

#[tauri::command]
fn register_default_pdf_app(_app: tauri::AppHandle) -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        use std::process::Command;

        const CREATE_NO_WINDOW: u32 = 0x08000000;

        let exe_path = std::env::current_exe()
            .map_err(|e| format!("No se pudo obtener la ruta del ejecutable: {}", e))?;
        let exe_raw = exe_path.to_string_lossy();
        let exe_str = exe_raw.trim_start_matches(r"\\?\").to_string();

        let doc_icon_str = _app
            .path()
            .resource_dir()
            .ok()
            .map(|dir| dir.join("icons").join("pdf-document.ico"))
            .filter(|p| p.exists())
            .map(|p| {
                let raw = p.to_string_lossy();
                format!("{},0", raw.trim_start_matches(r"\\?\"))
            })
            .unwrap_or_else(|| format!("{},0", exe_str));

        let open_cmd = format!("\"{}\" \"%1\"", exe_str);
        let open_icon = format!("{},0", exe_str);

        let reg_commands: Vec<Vec<&str>> = vec![
            vec!["add", r"HKCU\Software\Classes\KovaPDF.Document", "/ve", "/d", "Documento PDF (Kova PDF)", "/f"],
            vec!["add", r"HKCU\Software\Classes\KovaPDF.Document", "/v", "FriendlyTypeName", "/d", "Documento PDF (Kova PDF)", "/f"],
            vec!["add", r"HKCU\Software\Classes\KovaPDF.Document\DefaultIcon", "/ve", "/d", &doc_icon_str, "/f"],
            vec!["add", r"HKCU\Software\Classes\KovaPDF.Document\shell\open", "/ve", "/d", "Abrir con Kova PDF", "/f"],
            vec!["add", r"HKCU\Software\Classes\KovaPDF.Document\shell\open", "/v", "Icon", "/d", &open_icon, "/f"],
            vec!["add", r"HKCU\Software\Classes\KovaPDF.Document\shell\open\command", "/ve", "/d", &open_cmd, "/f"],
            vec!["add", r"HKCU\Software\Classes\.pdf\OpenWithProgids", "/v", "KovaPDF.Document", "/t", "REG_NONE", "/f"],
            vec!["add", r"HKCU\Software\KovaPDF\Capabilities", "/v", "ApplicationName", "/d", "Kova PDF", "/f"],
            vec!["add", r"HKCU\Software\KovaPDF\Capabilities", "/v", "ApplicationDescription", "/d", "Estudio PDF Nativo 100% Local para Windows", "/f"],
            vec!["add", r"HKCU\Software\KovaPDF\Capabilities\FileAssociations", "/v", ".pdf", "/d", "KovaPDF.Document", "/f"],
            vec!["add", r"HKCU\Software\RegisteredApplications", "/v", "Kova PDF", "/d", r"Software\KovaPDF\Capabilities", "/f"],
        ];

        for args in reg_commands {
            let _ = Command::new("reg")
                .args(&args)
                .creation_flags(CREATE_NO_WINDOW)
                .output();
        }

        // Refresh Windows Explorer icon cache silently without console window
        let _ = Command::new("ie4uinit.exe")
            .arg("-show")
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();

        // Open Windows 10/11 Default Apps panel directly via Explorer URI without spawning cmd/terminal
        let _ = Command::new("explorer.exe")
            .arg("ms-settings:defaultapps")
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();

        return Ok("Icono oficial Kova PDF registrado silenciosamente. Selecciona Kova PDF para archivos .pdf en Configuración de Windows.".to_string());
    }

    #[cfg(not(target_os = "windows"))]
    {
        Ok("En Windows 10/11, este botón registra el icono oficial de documento Kova PDF y abre Aplicaciones Predeterminadas.".to_string())
    }
}

#[tauri::command]
fn open_external_url(url: String) -> Result<(), String> {
    let trimmed = url.trim().to_string();
    if !trimmed.starts_with("https://") {
        return Err("Solo se permiten enlaces seguros HTTPS.".to_string());
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        use std::process::Command;

        const CREATE_NO_WINDOW: u32 = 0x08000000;

        Command::new("rundll32.exe")
            .args(["url.dll,FileProtocolHandler", &trimmed])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("No se pudo abrir el navegador predeterminado: {}", e))?;
        return Ok(());
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = trimmed;
        Ok(())
    }
}

#[tauri::command]
async fn download_and_install_update(
    app: tauri::AppHandle,
    download_url: String,
) -> Result<String, String> {
    let allowed_github = "https://github.com/Lycar-Desarrollos/PDF-LEF/releases/download/";
    let allowed_pages = "https://lycar-desarrollos.github.io/PDF-LEF/";
    let trimmed = download_url.trim().to_string();

    if !(trimmed.starts_with(allowed_github) || trimmed.starts_with(allowed_pages))
        || !trimmed.to_lowercase().ends_with(".exe")
    {
        return Err("Origen de actualización no verificado.".to_string());
    }

    #[cfg(target_os = "windows")]
    {
        use std::io::Read;
        use std::os::windows::process::CommandExt;
        use std::process::Command;

        const CREATE_NO_WINDOW: u32 = 0x08000000;

        let url_for_worker = trimmed.clone();
        let installer_path = tauri::async_runtime::spawn_blocking(move || -> Result<PathBuf, String> {
            let dest = std::env::temp_dir().join("KovaPDF_Update_Setup.exe");
            let _ = fs::remove_file(&dest);
            let dest_str = dest.to_string_lossy().to_string();

            // 1. Primary fast native download via Windows curl.exe (--ssl-no-revoke avoids corporate Schannel CRL blocks)
            let curl_ok = Command::new("curl.exe")
                .args([
                    "-fL",
                    "--ssl-no-revoke",
                    "--retry",
                    "2",
                    "--connect-timeout",
                    "15",
                    "-o",
                    &dest_str,
                    &url_for_worker,
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .status()
                .map(|s| s.success())
                .unwrap_or(false);

            // 2. Fallback download via PowerShell TLS 1.2 if curl.exe is unavailable or blocked
            if !curl_ok || !dest.exists() {
                let ps_dl = format!(
                    "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; Invoke-WebRequest -UseBasicParsing -Uri '{}' -OutFile '{}'",
                    url_for_worker.replace('\'', "''"),
                    dest_str.replace('\'', "''")
                );
                let ps_ok = Command::new("powershell.exe")
                    .args([
                        "-NoProfile",
                        "-NonInteractive",
                        "-WindowStyle",
                        "Hidden",
                        "-Command",
                        &ps_dl,
                    ])
                    .creation_flags(CREATE_NO_WINDOW)
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false);

                if !ps_ok {
                    return Err("Error al descargar el instalador desde el servidor global.".to_string());
                }
            }

            // 3. Validate downloaded binary size & Windows PE ('MZ') signature
            let meta = fs::metadata(&dest)
                .map_err(|_| "El archivo de actualización descargado no se encontró.".to_string())?;
            if meta.len() < 500_000 {
                let _ = fs::remove_file(&dest);
                return Err("La descarga del instalador quedó incompleta.".to_string());
            }

            let mut header = [0u8; 2];
            let mut file = fs::File::open(&dest)
                .map_err(|_| "No se pudo verificar el instalador descargado.".to_string())?;
            file.read_exact(&mut header)
                .map_err(|_| "Encabezado de instalador inválido.".to_string())?;
            if &header != b"MZ" {
                let _ = fs::remove_file(&dest);
                return Err("El archivo descargado no es un ejecutable válido de Windows.".to_string());
            }

            Ok(dest)
        })
        .await
        .map_err(|e| format!("Fallo interno en tarea de descarga: {}", e))??;

        // 4. Launch Tauri NSIS installer directly with official Passive + Relaunch + Update flags (/P /R /UPDATE).
        // If a legacy station installed Kova PDF into C:\Program Files (requiring UAC elevation, Win32 error 740),
        // seamlessly fall back to elevated ShellExecute via Start-Process -Verb RunAs.
        let direct_spawn = Command::new(&installer_path)
            .args(["/P", "/R", "/UPDATE"])
            .spawn();

        if let Err(spawn_err) = direct_spawn {
            let installer_escaped = installer_path
                .to_string_lossy()
                .replace('\'', "''");
            let ps_elevate = format!(
                "Start-Process -FilePath '{}' -ArgumentList '/P','/R','/UPDATE' -Verb RunAs",
                installer_escaped
            );
            let elevated_ok = Command::new("powershell.exe")
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-WindowStyle",
                    "Hidden",
                    "-Command",
                    &ps_elevate,
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .status()
                .map(|s| s.success())
                .unwrap_or(false);

            if !elevated_ok {
                return Err(format!(
                    "No se pudo iniciar la actualización automática: {}",
                    spawn_err
                ));
            }
        }

        let app_handle = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(350));
            app_handle.exit(0);
        });

        return Ok("Actualización verificada. Aplicando nueva versión y reiniciando Kova PDF...".to_string());
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = app;
        Ok(format!(
            "En Windows 10/11 descarga e instala automáticamente (/P /R /UPDATE) desde: {}",
            trimmed
        ))
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CustomFontMetaDisk {
    id: String,
    name: String,
    file_name: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct StoredCustomFontPayload {
    id: String,
    name: String,
    file_name: String,
    bytes: Vec<u8>,
}

fn is_safe_font_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 80
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn is_valid_font_magic(bytes: &[u8]) -> bool {
    if bytes.len() < 512 || bytes.len() > 25_000_000 {
        return false;
    }
    let head = &bytes[0..4];
    head == [0x00, 0x01, 0x00, 0x00] || head == b"OTTO" || head == b"true" || head == b"typ1"
}

fn custom_fonts_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let base = app
        .path()
        .app_local_data_dir()
        .map_err(|e| format!("No se pudo acceder al directorio local de datos: {}", e))?;
    let dir = base.join("custom_fonts");
    if !dir.exists() {
        fs::create_dir_all(&dir)
            .map_err(|e| format!("No se pudo crear la carpeta de tipografías: {}", e))?;
    }
    Ok(dir)
}

#[tauri::command]
fn read_system_font_bytes(candidates: Vec<String>) -> Result<Option<Vec<u8>>, String> {
    let mut search_dirs: Vec<PathBuf> = Vec::new();

    #[cfg(target_os = "windows")]
    {
        if let Ok(windir) = std::env::var("WINDIR") {
            search_dirs.push(PathBuf::from(windir).join("Fonts"));
        } else {
            search_dirs.push(PathBuf::from(r"C:\Windows\Fonts"));
        }
        if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
            search_dirs.push(
                PathBuf::from(local_app)
                    .join("Microsoft")
                    .join("Windows")
                    .join("Fonts"),
            );
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        search_dirs.push(PathBuf::from("/usr/share/fonts/truetype/roboto/unhinted/RobotoTTF"));
    }

    for raw in candidates {
        let clean = raw.trim();
        let lower = clean.to_lowercase();
        if clean.is_empty()
            || clean.contains('/')
            || clean.contains('\\')
            || clean.contains(':')
            || clean.contains("..")
            || !(lower.ends_with(".ttf") || lower.ends_with(".otf"))
        {
            continue;
        }

        for dir in &search_dirs {
            let candidate_path = dir.join(clean);
            if candidate_path.exists() {
                if let Ok(bytes) = fs::read(&candidate_path) {
                    if is_valid_font_magic(&bytes) {
                        return Ok(Some(bytes));
                    }
                }
            }
        }
    }

    Ok(None)
}

#[tauri::command]
fn save_custom_font_file(
    app: tauri::AppHandle,
    id: String,
    name: String,
    file_name: String,
    bytes: Vec<u8>,
) -> Result<(), String> {
    if !is_safe_font_id(&id) {
        return Err("Identificador de fuente no válido.".to_string());
    }
    if !is_valid_font_magic(&bytes) {
        return Err("El archivo no es una fuente TrueType (.ttf) u OpenType (.otf) válida.".to_string());
    }

    let dir = custom_fonts_dir(&app)?;
    let font_path = dir.join(format!("{}.font", id));
    let meta_path = dir.join(format!("{}.json", id));

    let meta = CustomFontMetaDisk {
        id,
        name: name.trim().chars().take(80).collect(),
        file_name: file_name.trim().chars().take(120).collect(),
    };
    let meta_json = serde_json::to_vec_pretty(&meta)
        .map_err(|e| format!("No se pudo serializar metadatos de la fuente: {}", e))?;

    fs::write(&font_path, bytes)
        .map_err(|e| format!("No se pudo guardar el archivo de fuente: {}", e))?;
    fs::write(&meta_path, meta_json)
        .map_err(|e| format!("No se pudo guardar el registro de la fuente: {}", e))?;

    Ok(())
}

#[tauri::command]
fn list_custom_font_files(app: tauri::AppHandle) -> Result<Vec<StoredCustomFontPayload>, String> {
    let dir = custom_fonts_dir(&app)?;
    let entries = match fs::read_dir(&dir) {
        Ok(rd) => rd,
        Err(_) => return Ok(Vec::new()),
    };

    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        let Ok(meta_raw) = fs::read(&path) else {
            continue;
        };
        let Ok(meta) = serde_json::from_slice::<CustomFontMetaDisk>(&meta_raw) else {
            continue;
        };
        if !is_safe_font_id(&meta.id) {
            continue;
        }
        let font_path = dir.join(format!("{}.font", meta.id));
        let Ok(bytes) = fs::read(&font_path) else {
            continue;
        };
        if !is_valid_font_magic(&bytes) {
            continue;
        }
        out.push(StoredCustomFontPayload {
            id: meta.id,
            name: meta.name,
            file_name: meta.file_name,
            bytes,
        });
    }

    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(out)
}

#[tauri::command]
fn delete_custom_font_file(app: tauri::AppHandle, id: String) -> Result<(), String> {
    if !is_safe_font_id(&id) {
        return Err("Identificador de fuente no válido.".to_string());
    }
    let dir = custom_fonts_dir(&app)?;
    let _ = fs::remove_file(dir.join(format!("{}.font", id)));
    let _ = fs::remove_file(dir.join(format!("{}.json", id)));
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
            let pdf_paths = extract_pdf_paths_from_args(&argv);
            if !pdf_paths.is_empty() {
                let _ = app.emit("open-external-pdf", pdf_paths);
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .invoke_handler(tauri::generate_handler![
            read_pdf_bytes,
            write_pdf_bytes,
            write_export_bytes,
            get_startup_pdf_path,
            get_startup_pdf_paths,
            set_window_title,
            register_default_pdf_app,
            open_external_url,
            download_and_install_update,
            read_system_font_bytes,
            save_custom_font_file,
            list_custom_font_files,
            delete_custom_font_file
        ])
        .run(tauri::generate_context!())
        .expect("Error al iniciar Kova PDF");
}
