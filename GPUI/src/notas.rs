use crate::{editor::nota::Nota, estado, html_nota};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
pub struct NotaDisco {
    pub ruta: PathBuf,
    pub nota: Nota,
    pub fecha: SystemTime,
}
pub fn listar() -> Result<Vec<NotaDisco>, String> {
    let carpeta = estado::carpeta_notas();
    let mut notas = listar_en(&carpeta)?;
    let documentos = carpeta.join("documentos");
    if documentos.is_dir() {
        notas.extend(listar_carpeta(&documentos, true)?);
    }
    notas.sort_by_key(|n| std::cmp::Reverse(n.fecha));
    Ok(notas)
}
pub fn listar_en(carpeta: &Path) -> Result<Vec<NotaDisco>, String> {
    fs::create_dir_all(carpeta).map_err(|e| e.to_string())?;
    listar_carpeta(carpeta, false)
}

fn listar_carpeta(carpeta: &Path, documentos: bool) -> Result<Vec<NotaDisco>, String> {
    let mut notas = Vec::new();
    for entrada in fs::read_dir(carpeta).map_err(|e| e.to_string())? {
        let entrada = entrada.map_err(|e| e.to_string())?;
        let ruta = entrada.path();
        if entrada.file_type().map_err(|e| e.to_string())?.is_file()
            && if documentos {
                es_html(&ruta)
            } else {
                ruta.extension().is_some_and(|s| s == "html")
            }
        {
            let bytes = fs::read(&ruta).map_err(|e| e.to_string())?;
            let fecha = entrada
                .metadata()
                .and_then(|m| m.modified())
                .map_err(|e| e.to_string())?;
            notas.push(NotaDisco {
                ruta,
                nota: html_nota::leer(&String::from_utf8_lossy(&bytes)),
                fecha,
            });
        }
    }
    notas.sort_by_key(|n| std::cmp::Reverse(n.fecha));
    Ok(notas)
}
pub fn es_html(ruta: &Path) -> bool {
    ruta.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("html") || ext.eq_ignore_ascii_case("htm"))
}

pub fn es_documento(ruta: &Path) -> bool {
    let carpeta = estado::carpeta_notas().join("documentos");
    es_html(ruta)
        && ruta.parent().is_some_and(|padre| {
            padre == carpeta || carpeta.canonicalize().is_ok_and(|canon| padre == canon)
        })
}

pub fn importar(ruta: &Path) -> Result<PathBuf, String> {
    importar_en(&estado::carpeta_notas().join("documentos"), ruta)
}

fn importar_en(carpeta: &Path, ruta: &Path) -> Result<PathBuf, String> {
    if !es_html(ruta) {
        return Err("Selecciona un archivo HTML".into());
    }
    let bytes = fs::read(ruta).map_err(|e| e.to_string())?;
    fs::create_dir_all(carpeta).map_err(|e| e.to_string())?;
    let carpeta = carpeta.canonicalize().map_err(|e| e.to_string())?;
    let nombre = ruta.file_name().ok_or("El documento necesita un nombre")?;
    let destino = carpeta.join(nombre);
    if fs::read(&destino).is_ok_and(|actual| actual == bytes) {
        return Ok(destino);
    }
    let destino = if destino.exists() {
        // Si hay otro documento con el mismo nombre, se conservan las dos copias.
        let base = ruta
            .file_stem()
            .ok_or("El documento necesita un nombre")?
            .to_string_lossy();
        let sello = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos();
        carpeta.join(format!("{base}-{sello}.html"))
    } else {
        destino
    };
    crate::archivos::escribir_bytes(&destino, &bytes)?;
    Ok(destino)
}

pub fn borrar(ruta: &Path) -> Result<(), String> {
    if es_documento(ruta) {
        let carpeta = estado::carpeta_notas().join("documentos");
        borrar_en(&carpeta.canonicalize().map_err(|e| e.to_string())?, ruta)
    } else {
        borrar_en(&estado::carpeta_notas(), ruta)
    }
}

pub fn nombre_nuevo() -> PathBuf {
    let mut numero = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("fecha posterior a 1970")
        .as_nanos();
    let mut nombre = Vec::new();
    while numero > 0 {
        nombre.push(b"0123456789abcdefghijklmnopqrstuvwxyz"[(numero % 36) as usize]);
        numero /= 36;
    }
    nombre.reverse();
    estado::carpeta_notas().join(format!(
        "{}.html",
        String::from_utf8(nombre).expect("dígitos ASCII")
    ))
}
pub fn resumen(nota: &Nota) -> (String, String) {
    let texto = nota.plano();
    let mut lineas = texto
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "\u{fffc}");
    (
        lineas.next().unwrap_or("Nueva nota").into(),
        lineas.next().unwrap_or("Sin más texto").into(),
    )
}
pub fn borrar_en(carpeta: &Path, ruta: &Path) -> Result<(), String> {
    if ruta.parent() != Some(carpeta)
        || ruta
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
        || !es_html(ruta)
    {
        return Err("La ruta no está directamente en la carpeta de notas".into());
    }
    fs::remove_file(ruta).map_err(|e| e.to_string())
}
#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn rechaza_rutas_fuera_de_la_carpeta() {
        assert!(
            borrar_en(
                Path::new("/tmp/notas"),
                Path::new("/tmp/notas/../otra.html")
            )
            .is_err()
        );
        assert!(borrar_en(Path::new("/tmp/notas"), Path::new("/tmp/otra.html")).is_err());
    }
    #[test]
    fn titulo_y_extracto_ignoran_lineas_vacias() {
        let n = html_nota::leer("<div>Título</div><div><br></div><div>Extracto</div>");
        assert_eq!(resumen(&n), ("Título".into(), "Extracto".into()));
    }
}

#[cfg(test)]
mod pruebas_disco {
    use super::*;
    #[test]
    fn importar_y_borrar_html_preserva_el_original() {
        let raiz = std::env::temp_dir().join(format!("notepad-importar-{}", std::process::id()));
        fs::create_dir_all(&raiz).expect("directorio para el documento original");
        let carpeta = raiz.join("documentos");
        let original = raiz.join("guia.HTM");
        let html = b"<style>h1 {color:blue}</style><h1>Guia</h1>";
        fs::write(&original, html).expect("original disponible");
        let copia = importar_en(&carpeta, &original).expect("copia gestionada");
        assert_eq!(fs::read(&copia).expect("copia legible"), html);
        assert_eq!(importar_en(&carpeta, &original).expect("reimportar"), copia);
        assert_eq!(listar_carpeta(&carpeta, true).expect("biblioteca").len(), 1);
        borrar_en(&carpeta, &copia).expect("eliminar solo la copia");
        assert_eq!(fs::read(original).expect("original intacto"), html);
        fs::remove_dir_all(raiz).expect("limpiar el directorio de prueba");
    }

    #[test]
    fn guardar_y_listar_ida_y_vuelta() {
        let carpeta = std::env::temp_dir().join(format!("notepad-notas-{}", std::process::id()));
        fs::create_dir_all(&carpeta).expect("carpeta temporal");
        let nota = html_nota::leer(
            r#"<div><b>España</b></div><ul class="tareas"><li class="hecha">Hecha</li></ul><img src="data:image/png;base64,YQ==">"#,
        );
        let ruta = carpeta.join("nota.html");
        crate::archivos::escribir_bytes(&ruta, html_nota::escribir(&nota).as_bytes())
            .expect("nota guardada");
        fs::write(carpeta.join("ignorado.txt"), b"otro").expect("archivo ajeno");
        let listado = listar_en(&carpeta).expect("lista de notas");
        assert_eq!(listado.len(), 1);
        assert_eq!(listado[0].ruta, ruta);
        assert_eq!(listado[0].nota, nota);
        borrar_en(&carpeta, &ruta).expect("borrado dentro de notas");
        assert!(listar_en(&carpeta).expect("lista vacía").is_empty());
        fs::remove_dir_all(carpeta).expect("carpeta temporal");
    }
}
