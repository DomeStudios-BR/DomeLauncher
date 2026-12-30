use std::{env, fs, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if env::var_os("CARGO_CFG_WINDOWS").is_some() {
        println!("cargo:rerun-if-changed=src/build/dome.rc");
        println!("cargo:rerun-if-changed=assets/icons/icon.ico");
        embed_resource::compile("src/build/dome.rc", embed_resource::NONE).manifest_required()?;
    }

    let pasta = "assets/instance-icons";
    println!("cargo:rerun-if-changed={pasta}");
    let saida = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut arquivos = fs::read_dir(pasta)?.collect::<Result<Vec<_>, _>>()?;
    arquivos.sort_by_key(|entrada| entrada.file_name());
    let mut codigo = String::from("match arquivo {\n");
    for entrada in arquivos {
        let caminho = entrada.path();
        if caminho.extension().is_none_or(|ext| ext != "png") {
            continue;
        }
        let nome = entrada.file_name().into_string().unwrap();
        let destino = saida.join(&nome);
        image::open(caminho)?
            .resize(192, 192, image::imageops::FilterType::Lanczos3)
            .save(&destino)?;
        codigo.push_str(&format!(
            "{nome:?} => Some(include_bytes!({destino:?}).as_slice()),\n"
        ));
    }
    codigo.push_str("_ => None }");
    fs::write(saida.join("miniaturas.rs"), codigo)?;
    Ok(())
}
