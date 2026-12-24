use bookos_ui::Tema;
use gpui::{prelude::*, *};

use crate::{
    editor::{
        fila::color,
        nota::{Alineacion, Bloque, Formato, Lista, Nota},
    },
    imagenes,
};

type Imagen = (u32, u32, std::sync::Arc<RenderImage>);

pub(crate) struct Html(Vec<Parte>);

enum Parte {
    Texto(Contenido),
    Tabla(Vec<Vec<Celda>>),
}

struct Celda {
    fondo: Option<Hsla>,
    contenido: Contenido,
}

struct Contenido {
    nota: Nota,
    imagenes: Vec<Option<Imagen>>,
}

impl Html {
    pub(crate) fn nueva(texto: &str, svg: &SvgRenderer) -> Self {
        use regex::Regex;
        use std::sync::OnceLock;
        static TABLAS: OnceLock<Regex> = OnceLock::new();
        static FILAS: OnceLock<Regex> = OnceLock::new();
        static CELDAS: OnceLock<Regex> = OnceLock::new();

        let tablas = TABLAS.get_or_init(|| Regex::new(
            r"(?is)<!--.*?-->|<(?:head|script|style)\b[^>]*>.*?</(?:head|script|style)\s*>|(<table\b[^>]*>(.*?)</table\s*>)"
        ).expect("patrón fijo de tablas HTML"));
        let filas = FILAS.get_or_init(|| {
            Regex::new(r"(?is)<tr\b[^>]*>(.*?)</tr\s*>").expect("patrón fijo de filas HTML")
        });
        let celdas = CELDAS.get_or_init(|| {
            Regex::new(r"(?is)<(td|th)\b([^>]*)>(.*?)</(?:td|th)\s*>")
                .expect("patrón fijo de celdas HTML")
        });
        let mut partes = Vec::new();
        let mut inicio = 0;
        for tabla in tablas.captures_iter(texto) {
            let (Some(bloque), Some(interior)) = (tabla.get(1), tabla.get(2)) else {
                continue;
            };
            // El lector de texto conserva las tablas anidadas aunque no pueda maquetarlas.
            if interior.as_str().to_ascii_lowercase().contains("<table") {
                continue;
            }
            let filas: Vec<Vec<Celda>> = filas
                .captures_iter(interior.as_str())
                .filter_map(|fila| {
                    let columnas: Vec<_> = celdas
                        .captures_iter(&fila[1])
                        .map(|celda| {
                            let fondo = crate::html_nota::estilo_tag(&celda[2], "background-color")
                                .as_deref()
                                .and_then(color);
                            let contenido = if celda[1].eq_ignore_ascii_case("th") {
                                Contenido::nuevo(&format!("<b>{}</b>", &celda[3]), svg)
                            } else {
                                Contenido::nuevo(&celda[3], svg)
                            };
                            Celda { fondo, contenido }
                        })
                        .collect();
                    (!columnas.is_empty()).then_some(columnas)
                })
                .collect();
            if !filas.is_empty() {
                partes.push(Parte::Texto(Contenido::nuevo(
                    &texto[inicio..bloque.start()],
                    svg,
                )));
                partes.push(Parte::Tabla(filas));
                inicio = bloque.end();
            }
        }
        partes.push(Parte::Texto(Contenido::nuevo(&texto[inicio..], svg)));
        Self(partes)
    }

    pub(crate) fn pintar(&self, tema: Tema, ancho: Pixels) -> AnyElement {
        let margen = (ancho / 26.).clamp(px(12.), px(32.));
        let disponible = (ancho - margen * 2.).max(px(1.));
        // En ventanas grandes la columna crece más despacio para limitar la longitud de línea.
        let medida = disponible.min(disponible / 2. + px(340.)).min(px(960.));
        let escala_titulos = (f32::from(medida) / 900.).clamp(0.65, 1.);
        div()
            .id("lectura-html")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .bg(tema.card)
            .px(margen)
            .child(
                div().w_full().max_w(medida).mx_auto().py(margen).children(
                    self.0
                        .iter()
                        .enumerate()
                        .map(|(indice, parte)| match parte {
                            Parte::Texto(contenido) => contenido.pintar(tema, escala_titulos),
                            Parte::Tabla(filas) => pintar_tabla(filas, indice, tema, medida),
                        }),
                ),
            )
            .into_any_element()
    }
}

fn pintar_tabla(filas: &[Vec<Celda>], indice: usize, tema: Tema, medida: Pixels) -> AnyElement {
    let columnas = filas.iter().map(Vec::len).max().unwrap_or_default();
    let minimo = px(186.) * columnas as f32;
    // Los recuadros de una fila admiten lectura seguida. Las tablas de datos conservan
    // las columnas para que cada valor siga debajo de su encabezado.
    let apilar = filas.len() == 1 && columnas > 1 && medida < px(260.) * columnas as f32;
    div()
        .id(("tabla-html", indice))
        .w_full()
        .my(px(10.))
        .when(filas.len() > 1 && medida < minimo, |d| {
            d.overflow_x_scroll()
        })
        .child(
            div()
                .w_full()
                .when(filas.len() > 1, |d| d.min_w(minimo))
                .children(filas.iter().map(|fila| {
                    div()
                        .flex()
                        .when(apilar, |d| d.flex_col())
                        .children(fila.iter().map(|celda| {
                            let mut tema_celda = tema;
                            tema_celda.card = celda.fondo.unwrap_or(tema.card);
                            div()
                                .min_w_0()
                                .when(!apilar, |d| d.flex_1())
                                .p(px(12.))
                                .border_1()
                                .border_color(tema.brd)
                                .bg(tema_celda.card)
                                .child(celda.contenido.pintar(tema_celda, 1.))
                        }))
                })),
        )
        .into_any_element()
}

impl Contenido {
    fn nuevo(texto: &str, svg: &SvgRenderer) -> Self {
        let nota = crate::html_nota::leer_previa(texto);
        let imagenes = nota
            .bloques
            .iter()
            .map(|bloque| {
                let Bloque::Imagen { fuente, ancho, .. } = bloque else {
                    return None;
                };
                if !fuente.starts_with("data:image/") {
                    return None;
                }
                let (ancho_natural, alto_natural) = imagenes::dimensiones(fuente, svg).ok()?;
                let ancho = ancho.unwrap_or(ancho_natural as f32).clamp(1., 720.) as u32;
                let alto = ((f64::from(alto_natural) * f64::from(ancho)) / f64::from(ancho_natural))
                    as u32;
                // Evita rasterizar los originales incrustados a tamaño arbitrario.
                if alto == 0 || alto > 2000 {
                    return None;
                }
                let imagen = imagenes::rasterizar(fuente, ancho, svg).ok()?;
                Some((ancho, alto, imagen))
            })
            .collect();
        Self { nota, imagenes }
    }

    fn pintar(&self, tema: Tema, escala_titulos: f32) -> AnyElement {
        let mut numero = 0;
        div()
            .flex()
            .flex_col()
            .children(self.nota.bloques.iter().zip(&self.imagenes).filter_map(
                |(bloque, imagen)| match bloque {
                    Bloque::Imagen { alineacion, .. } => {
                        numero = 0;
                        let (ancho, alto, imagen) = imagen.as_ref()?;
                        Some(
                            alinear(div().flex().py(px(8.)), *alineacion)
                                .child(
                                    img(imagen.clone())
                                        .w(px(*ancho as f32))
                                        .max_w_full()
                                        .aspect_ratio(*ancho as f32 / *alto as f32)
                                        .object_fit(ObjectFit::Contain),
                                )
                                .into_any_element(),
                        )
                    }
                    Bloque::Texto {
                        texto,
                        tramos,
                        lista,
                        alineacion,
                    } => {
                        if texto.trim().is_empty() {
                            return Some(div().h(px(6.)).into_any_element());
                        }
                        numero = if *lista == Lista::Numero {
                            numero + 1
                        } else {
                            0
                        };
                        let marcador = match lista {
                            Lista::Ninguna => None,
                            Lista::Numero => Some(format!("{numero}.")),
                            Lista::Vineta => Some("•".into()),
                            Lista::Tarea(hecha) => Some(if *hecha { "[x]" } else { "[ ]" }.into()),
                        };
                        let tamano = tramos
                            .iter()
                            .filter_map(|t| t.formato.tamano)
                            .fold(14., f32::max);
                        let tamano = tamano.min(22.) + (tamano - 22.).max(0.) * escala_titulos;
                        let mut posicion = 0;
                        let mut runs = Vec::new();
                        for tramo in tramos {
                            if posicion < tramo.rango.start {
                                runs.push(corrida(
                                    tramo.rango.start - posicion,
                                    &Formato::default(),
                                    tema,
                                ));
                            }
                            runs.push(corrida(tramo.rango.len(), &tramo.formato, tema));
                            posicion = tramo.rango.end;
                        }
                        if posicion < texto.len() {
                            runs.push(corrida(texto.len() - posicion, &Formato::default(), tema));
                        }
                        Some(
                            div()
                                .flex()
                                .gap(px(8.))
                                .mb(px(6.))
                                .children(
                                    marcador.map(|m| div().flex_none().min_w(px(16.)).child(m)),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_size(px(tamano))
                                        .line_height(px(tamano * 1.4))
                                        .when(*alineacion == Alineacion::Centro, |e| {
                                            e.text_center()
                                        })
                                        .when(*alineacion == Alineacion::Derecha, |e| {
                                            e.text_right()
                                        })
                                        .child(StyledText::new(texto.clone()).with_runs(runs)),
                                )
                                .into_any_element(),
                        )
                    }
                },
            ))
            .into_any_element()
    }
}

fn alinear(d: Div, alineacion: Alineacion) -> Div {
    match alineacion {
        Alineacion::Izquierda => d.justify_start(),
        Alineacion::Centro => d.justify_center(),
        Alineacion::Derecha => d.justify_end(),
    }
}

fn corrida(len: usize, formato: &Formato, tema: Tema) -> TextRun {
    let mut fuente = font(bookos_ui::FUENTE_UI);
    if formato.negrita {
        fuente.weight = FontWeight::BOLD;
    }
    if formato.cursiva {
        fuente.style = FontStyle::Italic;
    }
    let fondo = formato.fondo.as_deref().and_then(color);
    let debajo = fondo.unwrap_or(tema.card);
    let texto = formato.color.as_deref().and_then(color).unwrap_or(tema.tx);
    let tinta = if contraste(texto, debajo) >= 4.5 {
        texto
    } else if contraste(tema.tx, debajo) >= 4.5 {
        tema.tx
    } else if contraste(black(), debajo) >= 4.5 {
        black()
    } else {
        white()
    };
    TextRun {
        len,
        font: fuente,
        color: tinta,
        background_color: fondo,
        underline: formato.subrayado.then_some(UnderlineStyle {
            color: None,
            thickness: px(1.),
            wavy: false,
        }),
        strikethrough: formato.tachado.then_some(StrikethroughStyle {
            color: None,
            thickness: px(1.),
        }),
    }
}

fn contraste(a: Hsla, b: Hsla) -> f32 {
    fn luminancia(color: Hsla) -> f32 {
        let color = Rgba::from(color);
        let lineal = |c: f32| {
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lineal(color.r) + 0.7152 * lineal(color.g) + 0.0722 * lineal(color.b)
    }
    let (a, b) = (luminancia(a), luminancia(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[cfg(test)]
mod pruebas {
    use super::{Html, Parte};
    use gpui::SvgRenderer;
    use std::sync::Arc;

    #[test]
    fn la_vista_conserva_encabezados_y_celdas_sin_mostrar_el_codigo() {
        let svg = SvgRenderer::new(Arc::new(bookos_ui::Recursos(crate::iconos)));
        let html = Html::nueva(
            r##"<html><head><title>Metadatos</title><style>p {color:red}</style></head>
            <body><h1 style="font-size:21pt;color:#9bbce0">Guía</h1>
            <table><tr><th>A</th><td style="background-color:#1f242c">B</td></tr></table>
            <p>Final</p></body></html>"##,
            &svg,
        );
        let [
            Parte::Texto(inicio),
            Parte::Tabla(filas),
            Parte::Texto(final_),
        ] = html.0.as_slice()
        else {
            panic!("el documento contiene dos fragmentos y una tabla");
        };
        assert_eq!(inicio.nota.plano().trim(), "Guía");
        let crate::editor::nota::Bloque::Texto { tramos, .. } = &inicio.nota.bloques[0] else {
            panic!("el encabezado se representa como texto");
        };
        assert_eq!(tramos[0].formato.tamano, Some(28.));
        assert_eq!(tramos[0].formato.color.as_deref(), Some("#9bbce0"));
        assert_eq!(filas[0][0].contenido.nota.plano().trim(), "A");
        assert_eq!(filas[0][1].contenido.nota.plano().trim(), "B");
        assert!(filas[0][1].fondo.is_some());
        assert_eq!(final_.nota.plano().trim(), "Final");
    }
}
