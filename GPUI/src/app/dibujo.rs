use super::{Context, Dialogo, Vista};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use gpui::{prelude::*, *};
use std::{cell::Cell, fmt::Write as _, rc::Rc, sync::Arc};

const ANCHO: f32 = 960.;
const ALTO: f32 = 540.;
const ANCHO_INSERTADO: f32 = 520.;

// Los colores son parte del documento y deben verse igual con cualquier tema.
const COLORES: [(u32, &str); 8] = [
    (0x171719, "dibujo.negro"),
    (0xC62838, "dibujo.rojo"),
    (0xB95506, "dibujo.naranja"),
    (0x9B7300, "dibujo.amarillo"),
    (0x21734E, "dibujo.verde"),
    (0x1661D2, "dibujo.azul"),
    (0x773FBA, "dibujo.morado"),
    (0xBB3376, "dibujo.rosa"),
];
const GROSORES: [u8; 5] = [2, 5, 10, 20, 36];

#[derive(Clone, Copy)]
struct Pluma {
    color: u32,
    grosor: u8,
}

struct Trazo {
    pluma: Pluma,
    puntos: Vec<Point<Pixels>>,
}

#[derive(Clone, Copy)]
enum Descarte {
    Volver,
    Salir,
}

pub(super) struct Dibujo {
    pub(super) nota: usize,
    foco: FocusHandle,
    trazos: Vec<Trazo>,
    deshechos: Vec<Trazo>,
    pluma: Pluma,
    ya_en_pantalla_completa: bool,
    trazando: bool,
    cursor: Option<Point<Pixels>>,
    descarte: Option<Descarte>,
}

impl Dibujo {
    fn nuevo(nota: usize, foco: FocusHandle, ya_en_pantalla_completa: bool) -> Self {
        Self {
            nota,
            foco,
            trazos: Vec::new(),
            deshechos: Vec::new(),
            pluma: Pluma {
                color: COLORES[0].0,
                grosor: GROSORES[1],
            },
            ya_en_pantalla_completa,
            trazando: false,
            cursor: None,
            descarte: None,
        }
    }

    fn papel(zona: Bounds<Pixels>) -> Bounds<Pixels> {
        let escala = (zona.size.width / px(ANCHO)).min(zona.size.height / px(ALTO));
        let tamano = size(px(ANCHO * escala), px(ALTO * escala));
        Bounds::new(
            zona.origin
                + point(
                    (zona.size.width - tamano.width) / 2.,
                    (zona.size.height - tamano.height) / 2.,
                ),
            tamano,
        )
    }

    fn limitar(p: Point<Pixels>, grosor: u8) -> Point<Pixels> {
        let margen = px(f32::from(grosor) / 2.);
        point(
            p.x.clamp(margen, px(ANCHO) - margen),
            p.y.clamp(margen, px(ALTO) - margen),
        )
    }

    fn posicion(papel: Bounds<Pixels>, p: Point<Pixels>, grosor: u8) -> Point<Pixels> {
        Self::limitar((p - papel.origin) * (px(ANCHO) / papel.size.width), grosor)
    }

    fn agregar_trazo(&mut self, puntos: Vec<Point<Pixels>>) {
        self.deshechos.clear();
        self.trazos.push(Trazo {
            pluma: self.pluma,
            puntos,
        });
    }

    fn mover(&mut self, papel: Bounds<Pixels>, pos: Point<Pixels>) {
        if self.trazando {
            let trazo = self
                .trazos
                .last_mut()
                .expect("un trazo activo tiene un punto inicial");
            let punto = Self::posicion(papel, pos, trazo.pluma.grosor);
            if trazo
                .puntos
                .last()
                .is_some_and(|anterior| (*anterior - punto).magnitude() >= 1.)
            {
                trazo.puntos.push(punto);
            }
        }
    }

    fn fuente(trazos: &[Trazo]) -> Arc<str> {
        // El papel viaja con la tinta para conservar el contraste en ambos temas y al exportar.
        let mut svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{ANCHO}" height="{ALTO}"><rect width="{ANCHO}" height="{ALTO}" fill="white"/>"#
        );
        for trazo in trazos {
            let Pluma { color, grosor } = trazo.pluma;
            if let [punto] = trazo.puntos.as_slice() {
                write!(
                    svg,
                    r##"<circle cx="{:.2}" cy="{:.2}" r="{}" fill="#{color:06x}"/>"##,
                    f32::from(punto.x),
                    f32::from(punto.y),
                    f32::from(grosor) / 2.
                )
                .expect("escribir en String");
            } else {
                write!(
                    svg,
                    r##"<polyline fill="none" stroke="#{color:06x}" stroke-width="{grosor}" stroke-linecap="round" stroke-linejoin="round" points=""##,
                ).expect("escribir en String");
                for punto in &trazo.puntos {
                    write!(svg, "{:.2},{:.2} ", f32::from(punto.x), f32::from(punto.y))
                        .expect("escribir en String");
                }
                svg.push_str("\"/>");
            }
        }
        svg.push_str("</svg>");
        Arc::from(format!(
            "data:image/svg+xml;base64,{}",
            STANDARD.encode(svg)
        ))
    }

    fn pintar(&self, papel: Bounds<Pixels>, tema: bookos_ui::Tema, w: &mut Window) {
        let escala = papel.size.width / px(ANCHO);
        let situar = |p: Point<Pixels>| papel.origin + p * escala;
        let radio = px(14.);
        w.paint_shadows(papel, radio.into(), &tema.sombra_reposo());
        w.paint_quad(fill(papel, white()).corner_radii(radio));
        w.paint_layer(papel, |w| {
            for trazo in &self.trazos {
                let grosor = f32::from(trazo.pluma.grosor) * escala;
                let tinta = rgb(trazo.pluma.color);
                let punto_redondo = |p, w: &mut Window| {
                    let radio = px(grosor / 2.);
                    let centro = situar(p);
                    w.paint_quad(
                        fill(
                            Bounds::new(centro - point(radio, radio), size(radio * 2., radio * 2.)),
                            tinta,
                        )
                        .corner_radii(radio),
                    );
                };
                let mut puntos = trazo.puntos.as_slice();
                while let [inicio, _, ..] = puntos {
                    // GPUI tesela con índices u16; solapar el extremo evita cortes en trazos largos.
                    let fin = puntos.len().min(1024);
                    let mut ruta = PathBuilder::stroke(px(grosor));
                    ruta.move_to(situar(*inicio));
                    for p in &puntos[1..fin] {
                        ruta.line_to(situar(*p));
                    }
                    if let Ok(ruta) = ruta.build() {
                        w.paint_path(ruta, tinta);
                    }
                    punto_redondo(*inicio, w);
                    puntos = &puntos[fin - 1..];
                }
                punto_redondo(puntos[0], w);
            }
            if self.descarte.is_none()
                && self.foco.is_focused(w)
                && let Some(p) = self.cursor
            {
                let p = situar(p);
                w.paint_quad(fill(
                    Bounds::new(p - point(px(7.), px(1.)), size(px(14.), px(2.))),
                    black(),
                ));
                w.paint_quad(fill(
                    Bounds::new(p - point(px(1.), px(7.)), size(px(2.), px(14.))),
                    black(),
                ));
            }
        });
        if self.descarte.is_none() && self.foco.is_focused(w) && w.last_input_was_keyboard() {
            w.paint_quad(
                fill(papel, transparent_black())
                    .corner_radii(radio)
                    .border_widths(px(2.))
                    .border_color(black().opacity(0.66)),
            );
        }
    }

    fn teclado(&mut self, e: &KeyDownEvent) -> bool {
        let tecla = &e.keystroke;
        if tecla.modifiers.control || tecla.modifiers.alt || tecla.modifiers.platform {
            return false;
        }
        let cursor = self.cursor.unwrap_or(point(px(ANCHO / 2.), px(ALTO / 2.)));
        let avance = px(10.);
        let delta = match tecla.key.as_str() {
            "left" => point(-avance, px(0.)),
            "right" => point(avance, px(0.)),
            "up" => point(px(0.), -avance),
            "down" => point(px(0.), avance),
            "space" | " " => {
                self.cursor = Some(cursor);
                self.agregar_trazo(vec![Self::limitar(cursor, self.pluma.grosor)]);
                return true;
            }
            _ => return false,
        };
        let destino = Self::limitar(cursor + delta, self.pluma.grosor);
        if tecla.modifiers.shift && cursor != destino {
            self.agregar_trazo(vec![Self::limitar(cursor, self.pluma.grosor), destino]);
        }
        self.cursor = Some(destino);
        true
    }
}

impl Vista {
    pub(super) fn abrir_dibujo(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let editor = &self.pestanas[self.activa];
        if self.ajustes
            || self.lista_compacta && !self.amplia
            || editor.editor.read(cx).documento.nota().is_none()
        {
            return;
        }
        let dibujo = Dibujo::nuevo(editor.id, cx.focus_handle(), w.is_fullscreen());
        if !dibujo.ya_en_pantalla_completa && !self.entrando_en_pantalla_dibujo {
            self.entrando_en_pantalla_dibujo = true;
            w.toggle_fullscreen();
        }
        w.focus(&dibujo.foco, cx);
        self.dibujo = Some(dibujo);
        cx.notify();
    }

    pub(super) fn confirmar_salida_dibujo(
        &mut self,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if let Some(d) = &mut self.dibujo
            && !d.trazos.is_empty()
        {
            d.trazando = false;
            d.descarte = Some(Descarte::Salir);
            w.focus(&d.foco, cx);
            cx.notify();
            return true;
        }
        false
    }

    fn volver_dibujo(&mut self, enfocar_editor: bool, w: &mut Window, cx: &mut Context<Self>) {
        let d = self.dibujo.take().expect("lienzo abierto");
        if !d.ya_en_pantalla_completa && w.is_fullscreen() {
            self.entrando_en_pantalla_dibujo = false;
            w.toggle_fullscreen();
        }
        if let Some(i) = self.indice(d.nota) {
            self.activar(i, w, cx);
            if !enfocar_editor {
                // Un toque en la botonera no debe traer el teclado del compositor al volver.
                w.focus(&self.foco, cx);
            }
        }
        cx.notify();
    }

    fn insertar_dibujo(&mut self, enfocar_editor: bool, w: &mut Window, cx: &mut Context<Self>) {
        let d = self.dibujo.as_ref().expect("lienzo abierto");
        if !d.trazos.is_empty()
            && let Some(i) = self.indice(d.nota)
        {
            let fuente = Dibujo::fuente(&d.trazos);
            self.pestanas[i].editor.update(cx, |editor, cx| {
                editor.insertar_imagen_con_ancho(fuente, Some(ANCHO_INSERTADO), cx);
            });
            self.volver_dibujo(enfocar_editor, w, cx);
        }
    }

    pub(super) fn cancelar_dibujo(
        &mut self,
        enfocar_editor: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let d = self.dibujo.as_mut().expect("lienzo abierto");
        if d.descarte.take().is_some() {
            w.focus(&d.foco, cx);
        } else if d.trazos.is_empty() {
            self.volver_dibujo(enfocar_editor, w, cx);
        } else {
            d.trazando = false;
            d.descarte = Some(Descarte::Volver);
            w.focus(&d.foco, cx);
        }
        cx.notify();
    }

    pub(super) fn deshacer_trazo(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(d) = &mut self.dibujo
            && d.descarte.is_none()
        {
            d.trazando = false;
            if let Some(trazo) = d.trazos.pop() {
                d.deshechos.push(trazo);
            }
            w.focus(&d.foco, cx);
            cx.notify();
        }
    }

    pub(super) fn rehacer_trazo(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(d) = &mut self.dibujo
            && d.descarte.is_none()
            && let Some(trazo) = d.deshechos.pop()
        {
            d.trazando = false;
            d.trazos.push(trazo);
            w.focus(&d.foco, cx);
            cx.notify();
        }
    }

    pub(super) fn pagina_dibujo(
        &self,
        ventana: Size<Pixels>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        use bookos_ui::icono;

        let t = self.textos;
        let tm = self.tema;
        let d = self.dibujo.as_ref().expect("lienzo abierto");
        // En pantallas bajas, el lateral conserva altura de papel sin apretar los controles.
        let lateral = ventana.height < px(510.) && ventana.width >= px(560.);
        let zona = Rc::new(Cell::new(Bounds::default()));
        let superficie = {
            let entidad = cx.entity();
            let zona = zona.clone();
            canvas(
                move |bounds, _, _| {
                    let papel = Dibujo::papel(bounds);
                    zona.set(papel);
                    papel
                },
                move |_, papel, w, cx| {
                    if let Some(d) = &entidad.read(cx).dibujo {
                        d.pintar(papel, tm, w);
                    }
                },
            )
            .size_full()
        };
        let lienzo = div()
            .id("papel-dibujo")
            .when(d.descarte.is_none(), |el| {
                el.track_focus(&d.foco).tab_index(0).cursor_crosshair()
            })
            .relative()
            .rounded(px(20.))
            .min_h(px(100.))
            .min_w_0()
            .flex_1()
            .p(px(12.))
            .bg(bookos_ui::tema::mezclar(
                tm.win,
                tm.tx,
                if tm.oscuro { 0.96 } else { 0.93 },
            ))
            .child(superficie)
            .when(d.trazos.is_empty() && d.cursor.is_none(), |el| {
                el.child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap(px(8.))
                        .text_size(px(14.))
                        .text_color(bookos_ui::tema::mezclar(black(), white(), 0.64))
                        .child(icono(
                            "pincel",
                            22.,
                            bookos_ui::tema::mezclar(black(), white(), 0.64),
                        ))
                        .child(t.t("dibujo.papelVacio")),
                )
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener({
                    let zona = zona.clone();
                    move |this, e: &MouseDownEvent, w, cx| {
                        let papel = zona.get();
                        if papel.contains(&e.position)
                            && let Some(d) = &mut this.dibujo
                            && d.descarte.is_none()
                        {
                            d.agregar_trazo(vec![Dibujo::posicion(
                                papel,
                                e.position,
                                d.pluma.grosor,
                            )]);
                            d.trazando = true;
                            d.cursor = None;
                            w.focus(&d.foco, cx);
                            cx.notify();
                        }
                    }
                }),
            )
            .on_mouse_move(cx.listener({
                let zona = zona.clone();
                move |this, e: &MouseMoveEvent, _, cx| {
                    if let Some(d) = &mut this.dibujo
                        && d.trazando
                        && e.pressed_button == Some(MouseButton::Left)
                    {
                        d.mover(zona.get(), e.position);
                        cx.notify();
                    }
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseUpEvent, _, cx| {
                    if let Some(d) = &mut this.dibujo {
                        d.mover(zona.get(), e.position);
                        d.trazando = false;
                        cx.notify();
                    }
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, _| {
                    if let Some(d) = &mut this.dibujo {
                        d.trazando = false;
                    }
                }),
            )
            .on_key_down(cx.listener(|this, e, w, cx| {
                if this.dibujo.as_mut().is_some_and(|d| d.teclado(e)) {
                    w.prevent_default();
                    cx.stop_propagation();
                    cx.notify();
                }
            }));

        let boton = |id, etiqueta| {
            super::interfaz::control_tactil(&tm, div().id(id))
                .px(px(14.))
                .rounded(px(12.))
                .text_size(px(14.))
                .font_weight(FontWeight::SEMIBOLD)
                .bg(tm.card)
                .border_color(tm.brd)
                .when(id != "insertar-dibujo", |el| {
                    el.hover(move |s| s.bg(tm.hov))
                })
                .when(id == "cancelar-dibujo", |el| {
                    el.gap(px(6.)).child(icono("cerrar", 14., tm.tx))
                })
                .child(t.t(etiqueta))
        };

        let panel = if let Some(descarte) = d.descarte {
            div()
                .flex()
                .flex_none()
                .justify_center()
                .when(lateral, |el| el.w(px(208.)).items_start())
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_center()
                        .gap(px(12.))
                        .min_h(px(84.))
                        .p(px(12.))
                        .rounded(px(18.))
                        .border_1()
                        .border_color(tm.brd)
                        .bg(tm.card)
                        .shadow(tm.sombra_reposo())
                        .when(lateral, |el| el.w_full().flex_col().items_stretch())
                        .child(
                            div()
                                .px(px(4.))
                                .text_size(px(14.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(t.t("dibujo.aviso")),
                        )
                        .child(
                            boton("seguir-dibujo", "dibujo.seguir")
                                .track_focus(&d.foco)
                                .on_click(cx.listener(|this, evento: &ClickEvent, w, cx| {
                                    this.cancelar_dibujo(evento.is_keyboard(), w, cx)
                                })),
                        )
                        .child(
                            boton(
                                "descartar-dibujo",
                                if matches!(descarte, Descarte::Salir) {
                                    "dibujo.descartarSalir"
                                } else {
                                    "dibujo.descartar"
                                },
                            )
                            .bg(tm.sbg)
                            .on_click(cx.listener(
                                move |this, evento: &ClickEvent, w, cx| {
                                    this.volver_dibujo(evento.is_keyboard(), w, cx);
                                    if matches!(descarte, Descarte::Salir)
                                        && this.pedir_salir(w, cx)
                                    {
                                        this.dialogo = Some(Dialogo::Salir);
                                        this.confirmar(false, w, cx);
                                    }
                                },
                            )),
                        ),
                )
                .into_any_element()
        } else {
            self.herramientas_dibujo(d, lateral, cx)
        };

        div()
            .id("pagina-dibujo")
            .size_full()
            .px(px(20.))
            .py(px(12.))
            .bg(tm.win)
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .min_h(px(52.))
                    .px(px(4.))
                    .gap(px(8.))
                    .child(div().flex_1().min_w_0().flex().justify_start().when(
                        d.descarte.is_none(),
                        |el| {
                            el.child(boton("cancelar-dibujo", "dibujo.cancelar").on_click(
                                cx.listener(|this, evento: &ClickEvent, w, cx| {
                                    this.cancelar_dibujo(evento.is_keyboard(), w, cx)
                                }),
                            ))
                        },
                    ))
                    .child(
                        div()
                            .text_size(px(18.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(t.t("dibujo.nombre")),
                    )
                    .child(div().flex_1().min_w_0().flex().justify_end().when(
                        d.descarte.is_none(),
                        |el| {
                            let disponible = !d.trazos.is_empty();
                            el.child(
                                boton("insertar-dibujo", "dibujo.insertar")
                                    .flex_none()
                                    .when(disponible, |b| {
                                        b.bg(tm.blue)
                                            .text_color(tm.on_accent)
                                            .hover(|s| s.opacity(0.92))
                                            .on_click(cx.listener(
                                                |this, evento: &ClickEvent, w, cx| {
                                                    this.insertar_dibujo(
                                                        evento.is_keyboard(),
                                                        w,
                                                        cx,
                                                    )
                                                },
                                            ))
                                    })
                                    .when(!disponible, |b| {
                                        b.bg(tm.sbg)
                                            .text_color(tm.tx2)
                                            .tab_stop(false)
                                            .cursor(CursorStyle::Arrow)
                                    }),
                            )
                        },
                    )),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .gap(px(12.))
                    .when(!lateral, |el| el.flex_col())
                    .child(lienzo)
                    .child(panel),
            )
            .child(
                div()
                    .min_h(px(18.))
                    .flex_none()
                    .text_size(px(12.))
                    .text_color(bookos_ui::tema::mezclar(tm.tx, tm.win, 0.80))
                    .text_center()
                    .when(d.descarte.is_none(), |el| el.child(t.t("dibujo.ayuda"))),
            )
            .into_any_element()
    }

    fn herramientas_dibujo(&self, d: &Dibujo, lateral: bool, cx: &mut Context<Self>) -> AnyElement {
        use super::interfaz::{control_tactil, pista};
        use bookos_ui::icono;

        let tm = self.tema;
        let t = self.textos;
        let opcion = |id: ElementId, activa| {
            control_tactil(&tm, div().id(id))
                .size(px(44.))
                .flex_none()
                .rounded(px(12.))
                .when(activa, |el| el.bg(tm.hov))
                .hover(move |s| s.bg(tm.hov))
        };
        let grupo = |titulo: String| {
            div().flex().flex_col().gap(px(4.)).child(
                div()
                    .px(px(8.))
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(titulo),
            )
        };
        let muestras = COLORES.into_iter().map(|(color, etiqueta)| {
            let activo = d.pluma.color == color;
            pista(
                opcion(("tinta", color).into(), activo)
                    .child(
                        div()
                            .size(px(34.))
                            .rounded_full()
                            .border_2()
                            .border_color(if activo { tm.tx } else { transparent_black() })
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                div()
                                    .size(px(24.))
                                    .rounded_full()
                                    .bg(rgb(color))
                                    .border_1()
                                    .border_color(tm.tx.opacity(if tm.oscuro {
                                        0.53
                                    } else {
                                        0.23
                                    })),
                            ),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(d) = &mut this.dibujo {
                            d.pluma.color = color;
                            cx.notify();
                        }
                    })),
                t.t(etiqueta),
                tm,
            )
        });
        let grosores = GROSORES.into_iter().map(|grosor| {
            let activo = d.pluma.grosor == grosor;
            pista(
                opcion(("grosor", u32::from(grosor)).into(), activo)
                    .flex_col()
                    .gap(px(2.))
                    .border_color(if activo { tm.tx } else { transparent_black() })
                    .child(
                        div()
                            .h(px(15.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                div()
                                    .w(px(20.))
                                    .h(px(f32::from(grosor).sqrt() * 1.8))
                                    .rounded_full()
                                    .bg(tm.tx),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .when(activo, |el| el.underline())
                            .child(grosor.to_string()),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(d) = &mut this.dibujo {
                            d.pluma.grosor = grosor;
                            cx.notify();
                        }
                    })),
                format!("{grosor} px"),
                tm,
            )
        });
        let historial = [
            ("deshacer", "dibujo.deshacer", !d.trazos.is_empty()),
            ("rehacer", "dibujo.rehacer", !d.deshechos.is_empty()),
        ]
        .into_iter()
        .map(|(id, etiqueta, disponible)| {
            pista(
                opcion(id.into(), false)
                    .child(icono(id, 17., if disponible { tm.tx } else { tm.tx2 }))
                    .when(disponible, |el| {
                        el.on_click(cx.listener(move |this, _, w, cx| match id {
                            "deshacer" => this.deshacer_trazo(w, cx),
                            _ => this.rehacer_trazo(w, cx),
                        }))
                    })
                    .when(!disponible, |el| {
                        el.tab_stop(false).cursor(CursorStyle::Arrow)
                    }),
                t.t(etiqueta),
                tm,
            )
        });
        let color = COLORES
            .iter()
            .find(|(color, _)| *color == d.pluma.color)
            .expect("la tinta seleccionada pertenece a la paleta")
            .1;
        div()
            .flex()
            .flex_none()
            .justify_center()
            .when(lateral, |el| el.w(px(208.)))
            .child(
                div()
                    .id("herramientas-dibujo")
                    .flex()
                    .flex_wrap()
                    .min_w_0()
                    .justify_center()
                    .items_end()
                    .gap(px(12.))
                    .px(px(12.))
                    .py(px(8.))
                    .rounded(px(18.))
                    .border_1()
                    .border_color(tm.brd)
                    .bg(tm.card)
                    .shadow(tm.sombra_reposo())
                    .when(lateral, |el| {
                        el.w_full()
                            .flex_col()
                            .items_stretch()
                            .justify_start()
                            .flex_nowrap()
                            .overflow_y_scroll()
                            .gap(px(8.))
                    })
                    .child(div().flex().flex_none().children(historial))
                    .child(
                        grupo(format!("{} · {}", t.t("dibujo.color"), t.t(color)))
                            .child(div().flex().flex_wrap().children(muestras)),
                    )
                    .child(
                        grupo(t.t("dibujo.grosorPx")).child(
                            div()
                                .flex()
                                .flex_wrap()
                                .when(lateral, |el| el.max_w(px(144.)))
                                .children(grosores),
                        ),
                    ),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod pruebas {
    use super::{Dibujo, Pluma, Trazo};
    use crate::{
        editor::nota::{Alineacion, Bloque, Nota},
        html_nota, imagenes,
    };
    use gpui::{Bounds, SvgRenderer, point, px, size};
    use std::sync::Arc;

    #[test]
    fn el_dibujo_conserva_punto_y_trazo_al_guardar_y_recargar_la_nota() {
        let papel = Dibujo::papel(Bounds::new(
            point(px(10.), px(20.)),
            size(px(480.), px(300.)),
        ));
        let punto = Dibujo::posicion(papel, point(px(110.), px(85.)), 5);
        assert_eq!(punto, point(px(200.), px(100.)));
        let trazos = [
            Trazo {
                pluma: Pluma {
                    color: 0,
                    grosor: 5,
                },
                puntos: vec![punto],
            },
            Trazo {
                pluma: Pluma {
                    color: 0x1661D2,
                    grosor: 20,
                },
                puntos: vec![point(px(240.), px(140.)), point(px(300.), px(200.))],
            },
        ];
        let fuente = Dibujo::fuente(&trazos);
        let mut nota = Nota::default();
        nota.bloques.push(Bloque::Imagen {
            fuente: fuente.clone(),
            ancho: None,
            alineacion: Alineacion::Izquierda,
        });
        let recargada = html_nota::leer(&html_nota::escribir(&nota));
        let guardada = recargada
            .bloques
            .iter()
            .find_map(|bloque| match bloque {
                Bloque::Imagen { fuente, .. } => Some(fuente),
                _ => None,
            })
            .expect("la nota contiene la imagen incrustada");
        assert_eq!(guardada, &fuente);
        let svg = SvgRenderer::new(Arc::new(bookos_ui::Recursos(crate::iconos)));
        let render = imagenes::rasterizar(guardada, 480, &svg).expect("dibujo renderizable");
        let pixeles = render.as_bytes(0).expect("el dibujo tiene un fotograma");
        let pixel = |x: usize, y: usize| {
            let inicio = (y * 480 + x) * 4;
            &pixeles[inicio..inicio + 4]
        };
        assert_eq!(pixel(100, 50), &[0, 0, 0, 255]);
        assert_eq!(pixel(135, 85), &[210, 97, 22, 255]);
        assert_eq!(pixel(135, 89), &[210, 97, 22, 255]);
        assert_eq!(pixel(135, 95), &[255, 255, 255, 255]);
        assert_eq!(pixel(5, 5), &[255, 255, 255, 255]);
    }
}
