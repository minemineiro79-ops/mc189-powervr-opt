use image::imageops::FilterType;
use image::{GenericImageView, ImageFormat};
use std::collections::HashMap;
use std::env;
use std::fs::{self, File};
use std::io::{Cursor, Read, Write};
use std::path::Path;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

fn tune_options(mc_dir: &Path) {
    let opt_path = mc_dir.join("options.txt");
    if !opt_path.exists() {
        println!("options.txt nao encontrado (abra o 1.8.9 no Pojav ao menos 1 vez).");
        return;
    }

    let raw = fs::read_to_string(&opt_path).unwrap_or_default();
    let mut settings: HashMap<&str, &str> = HashMap::new();
    settings.insert("renderDistance", "4");
    settings.insert("mipmapLevels", "0");
    settings.insert("fboEnable", "false");
    settings.insert("fancyGraphics", "false");
    settings.insert("ao", "0");
    settings.insert("clouds", "false");
    settings.insert("particles", "2");
    settings.insert("useVbo", "true");
    settings.insert("maxFps", "60");

    let mut out_lines: Vec<String> = Vec::new();
    let mut written: Vec<&str> = Vec::new();

    for line in raw.lines() {
        if let Some((k, _)) = line.split_once(':') {
            if let Some(v) = settings.get(k) {
                out_lines.push(format!("{}:{}", k, v));
                written.push(k);
                continue;
            }
        }
        out_lines.push(line.to_string());
    }

    for (k, v) in settings {
        if !written.contains(&k) {
            out_lines.push(format!("{}:{}", k, v));
        }
    }

    if fs::write(&opt_path, out_lines.join("\n") + "\n").is_ok() {
        println!("options.txt ajustado com sucesso.");
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 3 {
        eprintln!("Uso: mc189_opt <pasta_.minecraft> <saida.zip> [tamanho_px]");
        return;
    }

    let mc_dir = Path::new(&args[1]);
    let out_zip = Path::new(&args[2]);
    let size: u32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(8);

    let jar_file = mc_dir.join("versions/1.8.9/1.8.9.jar");
    let file = File::open(&jar_file).expect("Nao encontrou versions/1.8.9/1.8.9.jar");
    let mut jar = ZipArchive::new(file).expect("JAR invalido");

    if let Some(parent) = out_zip.parent() {
        let _ = fs::create_dir_all(parent);
    }

    let out_file = File::create(out_zip).expect("Erro ao criar ZIP de saida");
    let mut zip_out = ZipWriter::new(out_file);
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    let meta = format!(
        r#"{{"pack":{{"pack_format":1,"description":"PowerVR Lite {}x{}"}}}}"#,
        size, size
    );
    zip_out.start_file("pack.mcmeta", opts).unwrap();
    zip_out.write_all(meta.as_bytes()).unwrap();

    let mut total = 0u32;

    for i in 0..jar.len() {
        let mut entry = match jar.by_index(i) {
            Ok(e) => e,
            Err(_) => continue,
        };
        let name = entry.name().to_string();

        if name.starts_with("assets/minecraft/textures/") && name.ends_with(".png.mcmeta") {
            continue;
        }

        let target = (name.starts_with("assets/minecraft/textures/blocks/")
            || name.starts_with("assets/minecraft/textures/items/"))
            && name.ends_with(".png");

        if target {
            let mut buf = Vec::new();
            if entry.read_to_end(&mut buf).is_err() {
                continue;
            }
            if let Ok(img) = image::load_from_memory(&buf) {
                let (w, h) = img.dimensions();
                let base = if h > w && w > 0 {
                    img.crop_imm(0, 0, w, w)
                } else {
                    img
                };
                let scaled = base.resize_exact(size, size, FilterType::Nearest);
                let mut png_buf = Cursor::new(Vec::new());
                if scaled.write_to(&mut png_buf, ImageFormat::Png).is_ok() {
                    zip_out.start_file(&name, opts).unwrap();
                    zip_out.write_all(png_buf.get_ref()).unwrap();
                    total += 1;
                }
            }
        }
    }

    zip_out.finish().unwrap();
    tune_options(mc_dir);

    println!("Concluido! {} texturas em {}x{} salvas em {:?}", total, size, size, out_zip);
}
