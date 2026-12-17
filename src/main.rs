// DraveCodex 1.0 - offline campagne-wiki voor D&D (Dravenlock, Roger & Claudio).
// Rust + WebView2. Het scherm staat in src/codex.html; dit bestand leest en schrijft
// de .md-pagina's in de codex-map, maakt de PDF en bewaart de instellingen.
#![windows_subsystem = "windows"]

use std::borrow::Cow;
use std::io::Write;
use std::path::{Path, PathBuf};

use base64::Engine;
use rfd::{FileDialog, MessageButtons, MessageDialog, MessageDialogResult, MessageLevel};
use serde_json::{json, Map, Value};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::platform::windows::IconExtWindows;
use tao::window::{Icon, Window, WindowBuilder};
use wry::{WebContext, WebView, WebViewBuilder};

const APP: &str = "DraveCodex";
const VERSIE: &str = env!("CARGO_PKG_VERSION");
const PAGINA: &str = include_str!("codex.html");
const LOGO: &[u8] = include_bytes!("../assets/icon128.png");
const CATS: [&str; 6] = ["NPC", "Locatie", "Item", "Sessie", "Lore", "Overig"];

// ---------------------------------------------------------------- hulpjes
fn app_map() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())).unwrap_or_else(|| PathBuf::from("."))
}
fn cfg_pad() -> PathBuf {
    app_map().join("dravecodex_config.json")
}
fn log_fout(s: &str) {
    let p = app_map().join("cache");
    let _ = std::fs::create_dir_all(&p);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p.join("error.log")) {
        let _ = writeln!(f, "{}", s);
    }
}
fn lees_cfg() -> Map<String, Value> {
    std::fs::read_to_string(cfg_pad()).ok()
        .and_then(|s| serde_json::from_str::<Value>(s.trim_start_matches('\u{feff}')).ok())
        .and_then(|v| v.as_object().cloned()).unwrap_or_default()
}
fn bewaar_cfg(c: &Map<String, Value>) {
    if let Ok(s) = serde_json::to_string_pretty(&Value::Object(c.clone())) {
        let _ = std::fs::write(cfg_pad(), s);
    }
}
fn t<'a>(en: bool, nl: &'a str, eng: &'a str) -> &'a str {
    if en { eng } else { nl }
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}
#[link(name = "shell32")]
extern "system" {
    fn ShellExecuteW(h: isize, op: *const u16, file: *const u16, params: *const u16, dir: *const u16, show: i32) -> isize;
    fn SHFileOperationW(op: *mut ShFileOp) -> i32;
}
#[link(name = "kernel32")]
extern "system" {
    fn GetUserDefaultLocaleName(buf: *mut u16, len: i32) -> i32;
}
#[repr(C)]
struct ShFileOp {
    hwnd: isize,
    func: u32,
    from: *const u16,
    to: *const u16,
    flags: u16,
    aborted: i32,
    mappings: *mut std::ffi::c_void,
    titel: *const u16,
}
fn open_met_windows(doel: &str) {
    let (op, f) = (wide("open"), wide(doel));
    unsafe { ShellExecuteW(0, op.as_ptr(), f.as_ptr(), std::ptr::null(), std::ptr::null(), 1) };
}
fn open_extern(url: &str) {
    if url.starts_with("https://") || url.starts_with("http://") || url.starts_with("mailto:") {
        open_met_windows(url);
    }
}
/// Naar de prullenbak (terug te halen), nooit hard wissen.
fn naar_prullenbak(p: &Path) -> bool {
    let mut van: Vec<u16> = p.to_string_lossy().encode_utf16().collect();
    van.push(0);
    van.push(0);
    let mut op = ShFileOp {
        hwnd: 0,
        func: 3,                        // FO_DELETE
        from: van.as_ptr(),
        to: std::ptr::null(),
        flags: 0x40 | 0x10 | 0x4 | 0x400, // ALLOWUNDO | NOCONFIRMATION | SILENT | NOERRORUI
        aborted: 0,
        mappings: std::ptr::null_mut(),
        titel: std::ptr::null(),
    };
    unsafe { SHFileOperationW(&mut op) == 0 && op.aborted == 0 }
}
fn systeem_nl() -> bool {
    let mut buf = [0u16; 85];
    let n = unsafe { GetUserDefaultLocaleName(buf.as_mut_ptr(), 85) };
    n > 1 && String::from_utf16_lossy(&buf[..(n as usize - 1)]).to_lowercase().starts_with("nl")
}
fn js(wv: &WebView, code: &str) {
    if let Err(e) = wv.evaluate_script(code) {
        log_fout(&format!("js: {e}"));
    }
}
fn toast(wv: &WebView, msg: &str) {
    js(wv, &format!("try{{DC.toast({})}}catch(_){{}}", Value::String(msg.to_string())));
}
fn melding(win: &Window, titel: &str, tekst: &str, niveau: MessageLevel) {
    let _ = MessageDialog::new().set_parent(win).set_level(niveau).set_title(titel).set_description(tekst).set_buttons(MessageButtons::Ok).show();
}
fn str_veld<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("")
}

// ---------------------------------------------------------------- codex-map en .md-pagina's
fn slugify(titel: &str) -> String {
    let s = titel.trim().to_lowercase();
    let mut uit = String::new();
    let mut spatie = false;
    for ch in s.chars() {
        if ch.is_whitespace() {
            spatie = true;
            continue;
        }
        if ch.is_alphanumeric() || ch == '_' || ch == '-' {
            if spatie && !uit.is_empty() {
                uit.push('-');
            }
            spatie = false;
            uit.push(ch);
        }
    }
    let uit = uit.trim_matches('-').to_string();
    if uit.is_empty() { "naamloos".into() } else { uit }
}
fn lees_md(tekst: &str) -> (String, String, String) {
    let tekst = tekst.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let (mut titel, mut cat, mut body) = (String::new(), "Overig".to_string(), tekst.clone());
    if tekst.starts_with("---") {
        if let Some(e) = tekst[3..].find("\n---").map(|i| i + 3) {
            let kop = &tekst[3..e];
            body = tekst[e + 4..].trim_start_matches('\n').to_string();
            for regel in kop.lines() {
                if let Some((k, v)) = regel.split_once(':') {
                    match k.trim().to_lowercase().as_str() {
                        "titel" | "title" => titel = v.trim().to_string(),
                        "categorie" | "category" => cat = v.trim().to_string(),
                        _ => {}
                    }
                }
            }
        }
    }
    (titel, cat, body)
}
fn titel_uit_slug(slug: &str) -> String {
    slug.replace('-', " ").split_whitespace().map(|w| {
        let mut c = w.chars();
        match c.next() {
            Some(f) => f.to_uppercase().collect::<String>() + &c.as_str().to_lowercase(),
            None => String::new(),
        }
    }).collect::<Vec<_>>().join(" ")
}
fn laad_paginas(map: &Path) -> Vec<Value> {
    let mut uit = Vec::new();
    let mut namen: Vec<PathBuf> = match std::fs::read_dir(map) {
        Ok(r) => r.filter_map(|e| e.ok().map(|e| e.path())).collect(),
        Err(_) => return uit,
    };
    namen.sort();
    for p in namen {
        let is_md = p.extension().map(|e| e.to_string_lossy().eq_ignore_ascii_case("md")).unwrap_or(false);
        if !is_md || !p.is_file() {
            continue;
        }
        let Ok(bytes) = std::fs::read(&p) else { continue };
        let tekst = String::from_utf8_lossy(&bytes).to_string();
        let slug = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let (mut titel, cat, body) = lees_md(&tekst);
        if titel.is_empty() {
            titel = titel_uit_slug(&slug);
        }
        uit.push(json!({"slug": slug, "title": titel, "cat": cat, "body": body}));
    }
    uit
}
fn naar_md(titel: &str, cat: &str, body: &str) -> String {
    let cat = if CATS.contains(&cat) { cat } else { "Overig" };
    let s = format!("---\ntitel: {}\ncategorie: {}\n---\n\n{}", titel.replace('\n', " "), cat, body);
    s.replace("\r\n", "\n").replace('\n', "\r\n")
}

struct Staat {
    cfg: Map<String, Value>,
    en: bool,
    map: PathBuf,
}
fn codex_map(cfg: &Map<String, Value>) -> PathBuf {
    let eigen = cfg.get("codex").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
    if !eigen.is_empty() {
        let p = PathBuf::from(&eigen);
        if p.is_dir() {
            return p;
        }
    }
    app_map().join("codex")
}
fn stuur_lijst(wv: &WebView, st: &Staat, kies: &str) {
    let _ = std::fs::create_dir_all(&st.map);
    let d = json!({"map": st.map.to_string_lossy(), "pages": laad_paginas(&st.map), "select": kies});
    js(wv, &format!("DC.load({d})"));
}
/// Schrijf een pagina. Geeft de (nieuwe) slug terug.
fn bewaar_pagina(st: &Staat, oud: &str, titel: &str, cat: &str, body: &str) -> Result<String, String> {
    std::fs::create_dir_all(&st.map).map_err(|e| e.to_string())?;
    let basis = slugify(titel);
    let mut slug = basis.clone();
    let mut n = 2;
    while slug.to_lowercase() != oud.to_lowercase() && st.map.join(format!("{slug}.md")).exists() {
        slug = format!("{basis}-{n}");
        n += 1;
    }
    let doel = st.map.join(format!("{slug}.md"));
    let tmp = st.map.join(format!(".{slug}.md.tmp"));
    std::fs::write(&tmp, naar_md(titel, cat, body)).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &doel).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        e.to_string()
    })?;
    if !oud.is_empty() && oud.to_lowercase() != slug.to_lowercase() {
        // titel veranderd: de inhoud staat nu in het nieuwe bestand, het oude kan weg
        let _ = std::fs::remove_file(st.map.join(format!("{oud}.md")));
    }
    Ok(slug)
}

// ---------------------------------------------------------------- PDF (elke bladzijde = één beeld, A4)
fn jpeg_maat(b: &[u8]) -> Option<(u32, u32)> {
    let mut i = 2;
    while i + 9 < b.len() {
        if b[i] != 0xFF {
            i += 1;
            continue;
        }
        let m = b[i + 1];
        if (0xC0..=0xCF).contains(&m) && m != 0xC4 && m != 0xC8 && m != 0xCC {
            let h = u16::from_be_bytes([b[i + 5], b[i + 6]]) as u32;
            let w = u16::from_be_bytes([b[i + 7], b[i + 8]]) as u32;
            return Some((w, h));
        }
        let len = u16::from_be_bytes([b[i + 2], b[i + 3]]) as usize;
        i += 2 + len;
    }
    None
}
fn bouw_pdf(beelden: &[Vec<u8>], titel: &str) -> Vec<u8> {
    let (pw, ph) = (595.28f32, 841.89f32);
    let mut out: Vec<u8> = Vec::new();
    let mut offs: Vec<usize> = Vec::new();
    out.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");
    let n = beelden.len();
    let obj = |out: &mut Vec<u8>, offs: &mut Vec<usize>, body: &[u8]| {
        offs.push(out.len());
        let nr = offs.len();
        out.extend_from_slice(format!("{nr} 0 obj\n").as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    };
    // 1 catalog, 2 pages, 3 info, dan per bladzijde: beeld, pagina, inhoud
    obj(&mut out, &mut offs, b"<< /Type /Catalog /Pages 2 0 R >>");
    let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", 5 + i * 3)).collect();
    obj(&mut out, &mut offs, format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), n).as_bytes());
    let mut hex = String::from("FEFF");
    for u in titel.encode_utf16() {
        hex.push_str(&format!("{u:04X}"));
    }
    obj(&mut out, &mut offs, format!("<< /Title <{hex}> /Creator (DraveCodex {VERSIE}) >>").as_bytes());
    for (i, b) in beelden.iter().enumerate() {
        let (w, h) = jpeg_maat(b).unwrap_or((1, 1));
        let mut body = format!("<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n", b.len()).into_bytes();
        body.extend_from_slice(b);
        body.extend_from_slice(b"\nendstream");
        obj(&mut out, &mut offs, &body);
        let beeld_nr = 4 + i * 3;
        obj(&mut out, &mut offs, format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {pw:.2} {ph:.2}] /Resources << /XObject << /Im0 {beeld_nr} 0 R >> >> /Contents {} 0 R >>", beeld_nr + 2).as_bytes());
        let s = format!("q {pw:.2} 0 0 {ph:.2} 0 0 cm /Im0 Do Q\n");
        let mut body = format!("<< /Length {} >>\nstream\n", s.len()).into_bytes();
        body.extend_from_slice(s.as_bytes());
        body.extend_from_slice(b"\nendstream");
        obj(&mut out, &mut offs, &body);
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", offs.len() + 1).as_bytes());
    for o in &offs {
        out.extend_from_slice(format!("{:010} 00000 n \n", o).as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R /Info 3 0 R >>\nstartxref\n{xref}\n%%EOF\n", offs.len() + 1).as_bytes());
    out
}

// ---------------------------------------------------------------- opdrachten uit het scherm
fn verwerk(win: &Window, wv: &WebView, st: &mut Staat, ruw: &str, cf: &mut ControlFlow) {
    let v: Value = match serde_json::from_str(ruw) {
        Ok(v) => v,
        Err(_) => return,
    };
    let en = st.en;
    match str_veld(&v, "cmd") {
        "ready" => stuur_lijst(wv, st, ""),
        "reload" => stuur_lijst(wv, st, str_veld(&v, "select")),
        "save" => {
            let titel = str_veld(&v, "title").trim().to_string();
            if titel.is_empty() {
                toast(wv, t(en, "Geef de pagina eerst een titel.", "Give the page a title first."));
                return;
            }
            match bewaar_pagina(st, str_veld(&v, "old"), &titel, str_veld(&v, "cat"), str_veld(&v, "body")) {
                Ok(slug) => {
                    if v.get("quit").and_then(|x| x.as_bool()).unwrap_or(false) {
                        *cf = ControlFlow::Exit;
                        return;
                    }
                    let stil = v.get("quiet").and_then(|x| x.as_bool()).unwrap_or(false);
                    if !stil {
                        stuur_lijst(wv, st, &slug);
                        js(wv, &format!("DC.saved({})", Value::String(slug)));
                    }
                }
                Err(e) => {
                    log_fout(&format!("opslaan: {e}"));
                    melding(win, APP, &format!("{}\n\n{e}", t(en, "Opslaan is niet gelukt.", "Saving failed.")), MessageLevel::Error);
                }
            }
        }
        "delete" => {
            let slug = str_veld(&v, "slug");
            if slug.is_empty() {
                return;
            }
            let titel = str_veld(&v, "title");
            let ja = MessageDialog::new().set_parent(win).set_level(MessageLevel::Warning).set_title(t(en, "Pagina verwijderen?", "Delete page?"))
                .set_description(format!("{}\n\n\u{201c}{titel}\u{201d}\n\n{}",
                    t(en, "Weet je zeker dat je deze pagina wilt verwijderen?", "Are you sure you want to delete this page?"),
                    t(en, "Hij gaat naar de prullenbak, dus je kunt hem terughalen.", "It goes to the Recycle Bin, so you can get it back.")))
                .set_buttons(MessageButtons::YesNo).show();
            if ja == MessageDialogResult::Yes {
                let p = st.map.join(format!("{slug}.md"));
                if naar_prullenbak(&p) {
                    toast(wv, t(en, "Naar de prullenbak verplaatst.", "Moved to the Recycle Bin."));
                } else {
                    melding(win, APP, t(en, "Verwijderen is niet gelukt.", "Deleting failed."), MessageLevel::Error);
                }
                stuur_lijst(wv, st, "");
            }
        }
        "choose_folder" => {
            if let Some(p) = FileDialog::new().set_parent(win).set_directory(&st.map).set_title(t(en, "Kies een codex-map", "Choose a codex folder")).pick_folder() {
                st.map = p.clone();
                st.cfg.insert("codex".into(), json!(p.to_string_lossy()));
                bewaar_cfg(&st.cfg);
                stuur_lijst(wv, st, "");
            }
        }
        "open_folder" => {
            let _ = std::fs::create_dir_all(&st.map);
            open_met_windows(&st.map.to_string_lossy());
        }
        "export_pdf" => {
            let beelden: Vec<Vec<u8>> = v.get("pages").and_then(|x| x.as_array()).map(|a| {
                a.iter().filter_map(|d| d.as_str()).filter_map(|d| {
                    let i = d.find(',')?;
                    base64::engine::general_purpose::STANDARD.decode(&d[i + 1..]).ok()
                }).collect()
            }).unwrap_or_default();
            if beelden.is_empty() {
                return;
            }
            let naam = str_veld(&v, "name");
            let naam = if naam.is_empty() { "Codex" } else { naam };
            let Some(mut pad) = FileDialog::new().set_parent(win).set_title(t(en, "PDF opslaan", "Save PDF"))
                .add_filter("PDF", &["pdf"]).set_file_name(format!("{naam}.pdf")).save_file() else {
                js(wv, "DC.busy(false)");
                return;
            };
            if !pad.extension().map(|e| e.to_string_lossy().eq_ignore_ascii_case("pdf")).unwrap_or(false) {
                pad = PathBuf::from(format!("{}.pdf", pad.to_string_lossy()));
            }
            match std::fs::write(&pad, bouw_pdf(&beelden, naam)) {
                Ok(_) => {
                    toast(wv, t(en, "PDF gemaakt.", "PDF created."));
                    open_met_windows(&pad.to_string_lossy());
                }
                Err(e) => melding(win, APP, &format!("{}\n\n{e}", t(en, "De PDF kon niet worden opgeslagen.", "Could not save the PDF.")), MessageLevel::Error),
            }
            js(wv, "DC.busy(false)");
        }
        "cfg" => {
            if let Some(k) = v.get("key").and_then(|x| x.as_str()) {
                st.cfg.insert(k.to_string(), v.get("value").cloned().unwrap_or(Value::Null));
                bewaar_cfg(&st.cfg);
                if k == "lang" {
                    let l = st.cfg.get("lang").and_then(|x| x.as_str()).unwrap_or("");
                    st.en = if l == "en" { true } else if l == "nl" { false } else { !systeem_nl() };
                }
            }
        }
        "zoom" => {
            let f = v.get("f").and_then(|x| x.as_f64()).unwrap_or(1.0).clamp(0.8, 2.2);
            let _ = wv.zoom(f);
            st.cfg.insert("zoom".into(), json!(f));
            bewaar_cfg(&st.cfg);
        }
        "open_url" => open_extern(str_veld(&v, "url")),
        "quit" => *cf = ControlFlow::Exit,
        _ => {}
    }
}

fn main() {
    std::panic::set_hook(Box::new(|info| log_fout(&format!("paniek: {info}"))));
    let cfg = lees_cfg();
    let l = cfg.get("lang").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let snl = systeem_nl();
    let en = if l == "en" { true } else if l == "nl" { false } else { !snl };
    let zoom = cfg.get("zoom").and_then(|x| x.as_f64()).unwrap_or(1.0).clamp(0.8, 2.2);
    let mut init = cfg.clone();
    init.insert("version".into(), json!(VERSIE));
    init.insert("sysnl".into(), json!(snl));
    init.insert("logo".into(), json!(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(LOGO))));
    let init = format!("window.__dcCfg = {};", Value::Object(init));

    let ev = EventLoopBuilder::<String>::with_user_event().build();
    let proxy = ev.create_proxy();
    let mut wb = WindowBuilder::new().with_title(APP).with_inner_size(tao::dpi::LogicalSize::new(1280.0, 840.0))
        .with_min_inner_size(tao::dpi::LogicalSize::new(640.0, 520.0));
    if let Ok(icon) = Icon::from_resource(1, None) {
        wb = wb.with_window_icon(Some(icon));
    }
    let win = match wb.build(&ev) {
        Ok(w) => w,
        Err(e) => {
            log_fout(&format!("venster: {e}"));
            return;
        }
    };
    let data = app_map().join("cache").join("webview");
    let _ = std::fs::create_dir_all(&data);
    let mut ctx = WebContext::new(Some(data));
    let wv = WebViewBuilder::new_with_web_context(&mut ctx)
        .with_initialization_script(&init)
        .with_custom_protocol("dravecodex".into(), |_id, req| {
            if req.uri().path() == "/" {
                wry::http::Response::builder().header("Content-Type", "text/html; charset=utf-8").body(Cow::Borrowed(PAGINA.as_bytes())).unwrap()
            } else {
                wry::http::Response::builder().status(404).body(Cow::Borrowed(&b""[..])).unwrap()
            }
        })
        .with_url("http://dravecodex.localhost/")
        .with_ipc_handler(move |req| {
            let _ = proxy.send_event(req.body().clone());
        })
        .with_navigation_handler(|url| {
            if url.starts_with("http://dravecodex.localhost") || url.starts_with("about:") || url.starts_with("data:") || url.starts_with("blob:") {
                true
            } else {
                open_extern(&url);
                false
            }
        })
        .with_new_window_req_handler(|url, _f| {
            open_extern(&url);
            wry::NewWindowResponse::Deny
        })
        .with_devtools(false)
        .build(&win);
    let wv = match wv {
        Ok(w) => w,
        Err(e) => {
            log_fout(&format!("webview: {e}"));
            melding(&win, APP, &format!("{}\n\n{e}", t(en,
                "De browser-motor van Windows (WebView2) kon niet starten. Installeer 'Microsoft Edge WebView2 Runtime' via microsoft.com en probeer opnieuw.",
                "The Windows browser engine (WebView2) could not start. Install 'Microsoft Edge WebView2 Runtime' from microsoft.com and try again.")), MessageLevel::Error);
            return;
        }
    };
    let _ = wv.zoom(zoom);
    let map = codex_map(&cfg);
    let mut st = Staat { cfg, en, map };
    ev.run(move |event, _, cf| {
        *cf = ControlFlow::Wait;
        let _ = &ctx;
        match event {
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                js(&wv, "try{DC.vraagSluiten()}catch(_){window.ipc.postMessage('{\"cmd\":\"quit\"}')}");
            }
            Event::UserEvent(s) => verwerk(&win, &wv, &mut st, &s, cf),
            _ => {}
        }
    });
}
