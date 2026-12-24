use super::*;
use bookos_ui::{
    controles::{self, EstiloBoton},
    icono,
};

const ANCHO_PANEL_NOTAS: Pixels = px(264.);

pub(super) fn control_tactil(tm: &Tema, control: Stateful<Div>) -> Stateful<Div> {
    let tm = *tm;
    control
        .tab_index(0)
        .min_h(px(44.))
        .min_w(px(44.))
        .border_2()
        .border_color(transparent_black())
        .focus_visible(move |s| s.border_color(tm.tx))
        .active(|s| s.opacity(0.9))
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
}

struct EtiquetaIcono(String, Tema);

impl Render for EtiquetaIcono {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .bg(self.1.card)
            .text_color(self.1.tx)
            .rounded(px(8.))
            .border_1()
            .border_color(self.1.brd)
            .px(px(8.))
            .py(px(4.))
            .text_size(px(13.))
            .child(self.0.clone())
    }
}

pub(super) fn pista(control: Stateful<Div>, etiqueta: String, tm: Tema) -> Stateful<Div> {
    control.tooltip(move |_, cx| cx.new(|_| EtiquetaIcono(etiqueta.clone(), tm)).into())
}

pub(super) fn boton(
    tm: &Tema,
    id: impl Into<ElementId>,
    texto: impl Into<SharedString>,
) -> Stateful<Div> {
    div()
        .id(id)
        .px(px(9.))
        .py(px(6.))
        .rounded(px(10.))
        .text_size(px(13.))
        .cursor_pointer()
        .hover({
            let hov = tm.hov;
            move |s| s.bg(hov)
        })
        .child(texto.into())
}
pub(super) fn boton_estado(
    tm: &Tema,
    id: impl Into<ElementId>,
    texto: impl Into<SharedString>,
    activo: bool,
) -> Stateful<Div> {
    boton(tm, id, texto).when(activo, |d| d.bg(tm.blue).text_color(tm.on_accent))
}
fn titulo(p: &Pestana, cx: &App) -> String {
    match &p.origen {
        Origen::Nota(_) => {
            notas::resumen(p.editor.read(cx).documento.nota().expect("pestaña de nota")).0
        }
        Origen::Archivo { ruta, .. } => ruta
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Sin título".into()),
    }
}
impl Vista {
    fn barra_ventana(&self, maximizada: bool, cx: &mut Context<Self>) -> AnyElement {
        let tm = self.tema;
        let mut controles = div()
            .flex()
            .gap(px(4.))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
        let tinta = bookos_ui::tema::mezclar(tm.tx, tm.win, 0.78);
        let placa = tm.tx.opacity(if tm.oscuro { 0.17 } else { 0.14 });
        for (id, svg, etiqueta) in [
            ("minimizar", "ventana-minimizar", "wm.minimize"),
            if maximizada {
                ("maximizar", "ventana-restaurar", "wm.restore")
            } else {
                ("maximizar", "ventana-maximizar", "wm.maximize")
            },
            ("cerrar", "ventana-cerrar", "wm.close"),
        ] {
            let cerrar = id == "cerrar";
            controles = controles.child(pista(
                control_tactil(&tm, div().id(id))
                    .group(id)
                    .size(px(44.))
                    .rounded(px(6.))
                    // La placa de 28 px deja el objetivo táctil de 44 px sin competir con la barra de edición.
                    .child(
                        div()
                            .id("placa")
                            .size(px(28.))
                            .rounded(px(6.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .group_hover(id, move |s| s.bg(if cerrar { tm.red } else { placa }))
                            .child(icono(svg, 14., tinta).group_hover(id, move |s| {
                                s.text_color(if cerrar { black() } else { tm.tx })
                            })),
                    )
                    .on_click(cx.listener(move |this, _, w, cx| match id {
                        "minimizar" => w.minimize_window(),
                        "maximizar" => w.zoom_window(),
                        _ => {
                            if this.pedir_salir(w, cx) {
                                if let Some(h) = this.previa.take()
                                    && let Err(e) = h.update(cx, |_, w, _| w.remove_window())
                                {
                                    eprintln!("bookos-notepad: vista previa ya cerrada: {e}");
                                }
                                w.remove_window();
                            }
                        }
                    })),
                self.textos.t(etiqueta),
                tm,
            ));
        }
        div()
            .id("barra-titulo")
            .h(px(44.))
            .flex_none()
            .pr(px(6.))
            .flex()
            .items_center()
            .justify_end()
            .on_mouse_down(MouseButton::Left, |ev, w, _| {
                if ev.click_count == 2 {
                    w.zoom_window();
                } else {
                    w.start_window_move();
                }
            })
            .child(controles)
            .into_any_element()
    }
    fn boton_icono(
        &self,
        id: &'static str,
        svg: &'static str,
        etiqueta: &'static str,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let tm = self.tema;
        let texto = self.textos.t(etiqueta);
        let con_etiqueta = matches!(id, "volver" | "importar-html");
        pista(
            control_tactil(&tm, div().id(id))
                .h(px(44.))
                .when(con_etiqueta, |d| {
                    d.px(px(8.)).gap(px(4.)).text_size(px(13.))
                })
                .when(!con_etiqueta, |d| d.w(px(44.)))
                .flex_none()
                .rounded(px(12.))
                .bg(tm.card)
                .hover(move |s| s.bg(tm.hov))
                .child(icono(svg, 18., tm.tx))
                .when(con_etiqueta, |d| d.child(texto.clone()))
                .on_click(
                    cx.listener(move |this, evento: &ClickEvent, w, cx| match id {
                        "alternar-lista" => {
                            // Dar foco a un campo durante un toque abre el teclado de BookOS.
                            let foco = if evento.is_keyboard() {
                                this.buscador.focus_handle(cx)
                            } else {
                                this.foco_lista.clone()
                            };
                            if w.viewport_size().width >= ANCHO_LISTA_LATERAL {
                                this.estado.settings.lista_oculta =
                                    !this.estado.settings.lista_oculta;
                                if this.estado.settings.lista_oculta {
                                    this.activar(this.activa, w, cx);
                                } else {
                                    w.focus(&foco, cx);
                                }
                                this.persistir(cx);
                            } else {
                                this.lista_compacta = true;
                                w.focus(&foco, cx);
                                cx.notify();
                            }
                        }
                        "volver" => {
                            this.activar(this.activa, w, cx);
                            if !evento.is_keyboard() {
                                w.focus(&this.foco, cx);
                            }
                        }
                        "insertar-imagen" => this.elegir(false, true, w, cx),
                        "tasks" => {
                            let editor = &this.pestanas[this.activa].editor;
                            editor.update(cx, |e, cx| e.bloque_formato("tasks", cx));
                            w.focus(&editor.focus_handle(cx), cx);
                        }
                        "importar-html" => this.importar_html(w, cx),
                        "borrar-nota" => {
                            let origen = &this.pestanas[this.activa].origen;
                            if let Some(ruta) = origen.ruta()
                                && (matches!(origen, Origen::Nota(_)) || notas::es_documento(ruta))
                            {
                                this.dialogo = Some(Dialogo::Borrar(ruta.to_path_buf()));
                                cx.notify();
                            }
                        }
                        _ => this.accion(id, w, cx),
                    }),
                ),
            texto,
            tm,
        )
    }

    fn barra(&self, amplia: bool, lista: bool, cx: &mut Context<Self>) -> AnyElement {
        let tm = self.tema;
        let t = self.textos;
        let nota = matches!(self.pestanas[self.activa].origen, Origen::Nota(_));
        let volver = self.ajustes || lista;
        let cabecera = div()
            .flex()
            .when(amplia, |d| d.flex_1())
            .when(!amplia, |d| d.w_full().flex_none())
            .min_w_0()
            .items_center()
            .gap(px(8.))
            .child(if volver {
                self.boton_icono("volver", "chevron-izquierda", "nav.volver", cx)
            } else {
                self.boton_icono(
                    "alternar-lista",
                    "lista",
                    if amplia { "tb.lista" } else { "nav.notas" },
                    cx,
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(22.))
                    .font_weight(FontWeight::BOLD)
                    .child(if self.ajustes {
                        t.t("settings")
                    } else if lista || nota {
                        t.t("notas.titulo")
                    } else {
                        titulo(&self.pestanas[self.activa], cx)
                    }),
            );

        let mut acciones = div()
            .flex()
            .flex_none()
            .flex_wrap()
            .items_center()
            .gap(px(6.));
        if !lista {
            if nota {
                acciones = acciones
                    .child(self.boton_icono("insertar-imagen", "foto-mas", "notas.imagen", cx))
                    .child(self.boton_icono("tasks", "lista-tareas", "notas.tareas", cx))
                    .child(
                        control_tactil(&tm, div().id("draw"))
                            .rounded(px(12.))
                            .bg(tm.card)
                            .px(px(10.))
                            .gap(px(6.))
                            .text_size(px(14.))
                            .hover(move |s| s.bg(tm.hov))
                            .child(icono("pincel", 18., tm.tx))
                            .child(t.t("dibujo.titulo"))
                            .on_click(cx.listener(|this, _, w, cx| this.abrir_dibujo(w, cx))),
                    );
            } else {
                acciones = acciones.child(self.boton_icono("save", "guardar", "tb.save", cx));
                if self.es_archivo_html(cx) {
                    if self.pestanas[self.activa]
                        .origen
                        .ruta()
                        .is_some_and(notas::es_documento)
                    {
                        acciones = acciones.child(self.boton_icono(
                            "borrar-nota",
                            "papelera",
                            "biblioteca.borrar",
                            cx,
                        ));
                    } else {
                        acciones = acciones.child(self.boton_icono(
                            "importar-html",
                            "biblioteca",
                            "biblioteca.importar",
                            cx,
                        ));
                    }
                    let leyendo = self.pestanas[self.activa].lectura_html.is_some();
                    acciones = acciones.child(
                        control_tactil(&tm, div().id("alternar-html"))
                            .rounded(px(12.))
                            .bg(tm.card)
                            .px(px(8.))
                            .gap(px(6.))
                            .text_size(px(13.))
                            .hover(move |s| s.bg(tm.hov))
                            .child(icono(if leyendo { "codigo" } else { "ojo" }, 16., tm.tx))
                            .child(if leyendo {
                                t.elegir("Ver código", "View source")
                            } else {
                                t.elegir("Ver documento", "View document")
                            })
                            .on_click(cx.listener(|this, _, w, cx| this.accion("preview", w, cx))),
                    );
                } else {
                    acciones = acciones.child(self.boton_icono("preview", "ojo", "tb.preview", cx));
                }
            }
        }
        acciones = acciones
            .child(self.boton_icono("open-file", "carpeta-abierta", "tb.open", cx))
            .child(self.boton_icono("new-tab-alt", "documento-texto", "nav.nuevoArchivo", cx))
            .child(self.boton_icono("settings", "engranaje", "tb.settings", cx))
            .child(
                control_tactil(&tm, div().id("new-tab"))
                    .px(px(10.))
                    .rounded(px(12.))
                    .bg(tm.blue)
                    .text_color(tm.on_accent)
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .gap(px(6.))
                    .hover(move |s| s.opacity(0.9))
                    .child(icono("mas", 18., tm.on_accent))
                    .child(t.t("notas.nueva"))
                    .on_click(cx.listener(|this, _, w, cx| this.nueva_nota(w, cx))),
            );
        div()
            .id("cabecera")
            .flex_none()
            .flex()
            .gap(px(8.))
            .pb(px(10.))
            .when(amplia, |d| d.items_center())
            .when(!amplia, |d| d.flex_col())
            .child(cabecera)
            .when(!self.ajustes, |d| d.child(acciones))
            .into_any_element()
    }

    fn lista_notas(&self, amplia: bool, cx: &mut Context<Self>) -> AnyElement {
        let tm = self.tema;
        let t = self.textos;
        let filtro = self.buscador.read(cx).texto().to_lowercase();
        let activa = self.pestanas[self.activa].origen.ruta();
        let mut filas = Vec::new();
        let mut grupo = String::new();
        for (i, n) in self.notas.iter().enumerate() {
            if !n.nota.plano().to_lowercase().contains(&filtro) {
                continue;
            }
            let g = crate::fechas::grupo(n.fecha, SystemTime::now(), t.ingles);
            if g != grupo {
                grupo = g;
                filas.push(
                    div()
                        .mt(px(16.))
                        .mb(px(6.))
                        .px(px(12.))
                        .text_size(px(12.))
                        .text_color(tm.tx2)
                        .child(grupo.clone())
                        .into_any_element(),
                );
            }
            let (titulo, extracto) = notas::resumen(&n.nota);
            let miniatura = self.miniaturas.get(&n.ruta);
            filas.push(
                control_tactil(
                    &tm,
                    div().id(std::sync::Arc::<std::path::Path>::from(n.ruta.as_path())),
                )
                .min_h(px(56.))
                .mb(px(2.))
                .px(px(12.))
                .py(px(8.))
                .rounded(px(14.))
                .flex()
                .items_center()
                .gap(px(10.))
                .cursor_pointer()
                .when(activa == Some(n.ruta.as_path()), |d| {
                    d.bg(tm.blue.opacity(0.10))
                })
                .hover(move |s| s.bg(tm.hov))
                .on_click(cx.listener(move |this, evento: &ClickEvent, w, cx| {
                    if Arrastre::permite_click(&this.arrastre_lista, evento) {
                        this.abrir_nota(i, w, cx);
                    }
                }))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            div()
                                .truncate()
                                .text_size(px(14.))
                                .font_weight(if activa == Some(n.ruta.as_path()) {
                                    FontWeight::SEMIBOLD
                                } else {
                                    FontWeight::MEDIUM
                                })
                                .child(titulo),
                        )
                        .child(
                            div()
                                .flex()
                                .gap(px(6.))
                                .text_size(px(11.5))
                                .text_color(tm.tx2)
                                .child(
                                    div()
                                        .flex_none()
                                        .text_color(tm.tx)
                                        .child(crate::fechas::corta(n.fecha)),
                                )
                                .child(div().min_w_0().truncate().child(extracto)),
                        ),
                )
                .when_some(miniatura, |d, imagen| {
                    d.child(
                        div()
                            .size(px(40.))
                            .flex_none()
                            .rounded(px(8.))
                            .overflow_hidden()
                            .child(img(imagen.clone()).size_full().rounded(px(8.))),
                    )
                })
                .into_any_element(),
            );
        }
        let vacia = filas.is_empty();
        div()
            .id("notas")
            .track_focus(&self.foco_lista)
            .when(amplia, |d| d.w(ANCHO_PANEL_NOTAS).h_full().flex_none())
            .when(!amplia, |d| d.flex_1().min_h_0())
            .p(px(8.))
            .pt(px(10.))
            .bg(tm.card)
            .rounded(px(22.))
            .shadow(tm.sombra_reposo())
            .flex()
            .flex_col()
            .child(
                div()
                    .min_h(px(44.))
                    .mx(px(4.))
                    .px(px(12.))
                    .gap(px(8.))
                    .flex_none()
                    .bg(tm.sbg)
                    .rounded(px(12.))
                    .flex()
                    .items_center()
                    .text_size(px(13.))
                    .child(icono("buscar", 16., tm.tx2))
                    .child(div().flex().flex_1().min_w_0().child(self.buscador.clone())),
            )
            .when(self.cargando_notas, |d| {
                d.child(
                    div()
                        .mt(px(16.))
                        .text_color(tm.tx2)
                        .child(t.elegir("Cargando…", "Loading…")),
                )
            })
            .when_some(self.error_notas.as_ref(), |d, error| {
                d.child(
                    div()
                        .mt(px(12.))
                        .text_size(px(13.))
                        .text_color(tm.red)
                        .child(error.clone())
                        .child(boton(&tm, "reintentar", t.t("notas.reintentar")).on_click(
                            cx.listener(|this, _, w, cx| this.cargar_notas(false, w, cx)),
                        )),
                )
            })
            .when(
                vacia && !self.cargando_notas && self.error_notas.is_none(),
                |d| {
                    d.child(
                        div()
                            .mt(px(18.))
                            .text_color(tm.tx2)
                            .text_size(px(13.))
                            .child(if filtro.is_empty() {
                                t.elegir(
                                    "Todavía no hay notas. Crea una para empezar.",
                                    "No notes yet. Create one to start.",
                                )
                            } else {
                                t.t("notas.sinResultados").replace("{texto}", &filtro)
                            }),
                    )
                },
            )
            .child(
                div()
                    .id("lista-notas")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll_notas)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, evento: &MouseDownEvent, _, _| {
                            this.arrastre_lista = Some(Arrastre::EnEspera {
                                inicio: evento.position.y,
                                offset: this.scroll_notas.offset().y,
                            });
                        }),
                    )
                    .on_mouse_move(cx.listener(|this, evento: &MouseMoveEvent, _, cx| {
                        if evento.pressed_button == Some(MouseButton::Left)
                            && let Some(arrastre) = &mut this.arrastre_lista
                            && let Some(y) = arrastre
                                .desplazar(evento.position.y, this.scroll_notas.max_offset().y)
                        {
                            this.scroll_notas.set_offset(point(px(0.), y));
                            cx.notify();
                        }
                    }))
                    .pb(px(10.))
                    .children(filas),
            )
            .into_any_element()
    }
    fn pestanas(&self, cx: &mut Context<Self>) -> AnyElement {
        let tm = self.tema;
        let t = self.textos;
        div()
            .id("pestanas")
            .flex()
            .flex_none()
            .mb(px(10.))
            .p(px(3.))
            .gap(px(4.))
            .bg(tm.card)
            .rounded(px(14.))
            .overflow_x_scroll()
            .track_scroll(&self.scroll_pestanas)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, evento: &MouseDownEvent, _, _| {
                    this.arrastre_pestanas = Some(Arrastre::EnEspera {
                        inicio: evento.position.x,
                        offset: this.scroll_pestanas.offset().x,
                    });
                }),
            )
            .on_mouse_move(cx.listener(|this, evento: &MouseMoveEvent, _, cx| {
                if evento.pressed_button == Some(MouseButton::Left)
                    && let Some(arrastre) = &mut this.arrastre_pestanas
                    && let Some(x) =
                        arrastre.desplazar(evento.position.x, this.scroll_pestanas.max_offset().x)
                {
                    this.scroll_pestanas.set_offset(point(x, px(0.)));
                    cx.notify();
                }
            }))
            .children(self.pestanas.iter().enumerate().map(|(i, p)| {
                let nombre = titulo(p, cx);
                let activa = i == self.activa;
                div()
                    .flex()
                    .flex_none()
                    .w(px(186.))
                    .gap(px(2.))
                    .rounded(px(12.))
                    .when(activa, |d| d.bg(tm.blue.opacity(0.10)))
                    .child(pista(
                        control_tactil(&tm, div().id(("pestana", p.id)))
                            .flex_1()
                            .justify_start()
                            .px(px(6.))
                            .gap(px(4.))
                            .rounded(px(12.))
                            .text_size(px(13.))
                            .when(activa, |d| d.font_weight(FontWeight::BOLD))
                            .hover(move |s| s.bg(tm.hov))
                            .child(div().truncate().child(nombre.clone()))
                            .when(p.sucia, |d| d.child(icono("editar", 12., tm.tx)))
                            .on_click(cx.listener(move |this, evento: &ClickEvent, w, cx| {
                                if Arrastre::permite_click(&this.arrastre_pestanas, evento) {
                                    this.activar(i, w, cx);
                                }
                            })),
                        if p.sucia {
                            format!("{nombre} · {}", t.t("nav.sinGuardar"))
                        } else {
                            nombre
                        },
                        tm,
                    ))
                    .child(pista(
                        control_tactil(&tm, div().id(("cerrar-pestana", p.id)))
                            .rounded(px(12.))
                            .hover(move |s| s.bg(tm.hov))
                            .child(icono("cerrar", 14., tm.tx))
                            .on_click(cx.listener(move |this, evento: &ClickEvent, w, cx| {
                                if Arrastre::permite_click(&this.arrastre_pestanas, evento) {
                                    this.pedir_cerrar(i, w, cx);
                                }
                            })),
                        t.t("wm.close"),
                        tm,
                    ))
            }))
            .into_any_element()
    }

    fn formato(&self, cx: &mut Context<Self>) -> AnyElement {
        let tm = self.tema;
        let p = &self.pestanas[self.activa];
        let e = p.editor.read(cx);
        let mut fila = div()
            .id("formato")
            .flex()
            .flex_shrink_0()
            .items_center()
            .min_h(px(38.))
            .p(px(4.))
            .bg(tm.card)
            .rounded(px(14.))
            .shadow(tm.sombra_reposo())
            .gap(px(2.))
            .flex_wrap();
        let alineacion = e
            .documento
            .nota()
            .and_then(|n| n.bloques.get(e.documento.texto().linea_de(e.cursor())))
            .and_then(|b| match b {
                crate::editor::nota::Bloque::Texto { alineacion, .. } => Some(*alineacion),
                _ => None,
            });
        use crate::editor::nota::Alineacion;
        for (id, svg, activo) in [
            ("bold", "negrita", e.formato.negrita),
            ("italic", "cursiva", e.formato.cursiva),
            ("underline", "subrayado", e.formato.subrayado),
            ("strike", "tachado", e.formato.tachado),
            ("list", "lista", false),
            ("number", "lista-numerada", false),
            (
                "left",
                "alinear-izquierda",
                alineacion == Some(Alineacion::Izquierda),
            ),
            (
                "center",
                "alinear-centro",
                alineacion == Some(Alineacion::Centro),
            ),
            (
                "right",
                "alinear-derecha",
                alineacion == Some(Alineacion::Derecha),
            ),
        ] {
            if ["list", "left"].contains(&id) {
                fila = fila.child(div().flex_none().w(px(1.)).h(px(18.)).mx(px(4.)).bg(tm.div));
            }
            let control = control_tactil(&tm, div().id(id))
                .flex_none()
                .rounded(px(10.))
                .when(activo, |d| d.bg(tm.blue))
                .hover(move |s| if activo { s.opacity(0.9) } else { s.bg(tm.hov) })
                .child(icono(svg, 16., if activo { tm.on_accent } else { tm.tx }));
            fila = fila.child(control.on_click(cx.listener(move |this, _, w, cx| {
                let editor = &this.pestanas[this.activa].editor;
                editor.update(cx, |e, cx| {
                    if ["list", "number", "left", "center", "right"].contains(&id) {
                        e.bloque_formato(id, cx);
                    } else {
                        e.dar_formato(id, None, cx);
                    }
                });
                w.focus(&editor.focus_handle(cx), cx);
            })));
        }
        if e.imagen_seleccionada.is_some() {
            for (id, etiqueta) in [
                ("original", "imagen.original"),
                ("fit", "imagen.ajustar"),
                ("left", "imagen.izquierda"),
                ("center", "imagen.centro"),
                ("right", "imagen.derecha"),
                ("delete", "imagen.quitar"),
            ] {
                fila = fila.child(
                    control_tactil(&tm, div().id((ElementId::from("imagen"), id)))
                        .flex_none()
                        .rounded(px(10.))
                        .px(px(8.))
                        .text_size(px(13.))
                        .hover(move |s| s.bg(tm.hov))
                        .child(self.textos.t(etiqueta))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.pestanas[this.activa]
                                .editor
                                .update(cx, |e, cx| e.imagen_accion(id, cx))
                        })),
                );
            }
        }
        fila = fila.child(div().w(px(1.)).h(px(18.)).mx(px(6.)).bg(tm.div));
        for (id, svg) in [("color", "tamano-texto"), ("background", "resaltador")] {
            fila = fila.child(
                control_tactil(&tm, div().id(id))
                    .rounded(px(10.))
                    .hover(move |s| s.bg(tm.hov))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .when(id == "color", |d| d.border_b_2().border_color(tm.blue))
                            .when(id == "background", |d| {
                                // Negro y no `tm.tx`: en oscuro `tx` es blanco y sobre
                                // `--yellow` da 1,4–1,5:1. Negro mide 13,9:1 (#FFCC00) y
                                // 14,9:1 (#FFD60A).
                                d.px(px(4.))
                                    .rounded(px(6.))
                                    .bg(tm.yellow)
                                    .text_color(black())
                            })
                            .child(icono(
                                svg,
                                16.,
                                if id == "background" { black() } else { tm.tx },
                            )),
                    )
                    .on_click(cx.listener(move |this, _, w, cx| {
                        let editor = &this.pestanas[this.activa].editor;
                        editor.update(cx, |e, cx| {
                            let actual = if id == "color" {
                                e.formato.color.as_deref()
                            } else {
                                e.formato.fondo.as_deref()
                            };
                            let paleta = ["#d32f2f", "#1565c0", "#2e7d32", "#f9a825"];
                            let siguiente = actual
                                .and_then(|c| paleta.iter().position(|p| *p == c))
                                .map_or(Some(paleta[0]), |i| paleta.get(i + 1).copied());
                            e.dar_formato(id, siguiente.map(str::to_owned), cx);
                        });
                        w.focus(&editor.focus_handle(cx), cx);
                    })),
            );
        }
        fila.child(div().w(px(1.)).h(px(18.)).mx(px(6.)).bg(tm.div))
            .child(
                control_tactil(&tm, div().id("clear"))
                    .rounded(px(10.))
                    .hover(move |s| s.bg(tm.hov))
                    .child(icono("limpieza", 14., tm.tx))
                    .on_click(cx.listener(|this, _, w, cx| {
                        let editor = &this.pestanas[this.activa].editor;
                        editor.update(cx, |e, cx| e.dar_formato("clear", None, cx));
                        w.focus(&editor.focus_handle(cx), cx);
                    })),
            )
            .into_any_element()
    }
    fn cabecera_nota(&self, cx: &mut Context<Self>) -> AnyElement {
        let tm = self.tema;
        let p = &self.pestanas[self.activa];
        let fecha = p
            .origen
            .ruta()
            .and_then(|r| self.notas.iter().find(|n| n.ruta == r))
            .map(|n| n.fecha)
            .unwrap_or_else(SystemTime::now);
        let estado = match &p.guardado {
            Guardado::Nuevo => self.textos.t("notas.guardado.nuevo"),
            Guardado::Pendiente => self.textos.t("notas.guardado.pendiente"),
            Guardado::Guardando => self.textos.t("notas.guardado.guardando"),
            Guardado::Listo => self.textos.t("notas.guardado.guardado"),
            Guardado::Error(e) => format!(
                "{}: {e}",
                self.textos
                    .elegir("Error · pulsa para reintentar", "Error · click to retry")
            ),
        };
        div()
            .flex_none()
            .pt(px(14.))
            .px(px(26.))
            .flex()
            .items_center()
            .justify_center()
            .gap(px(12.))
            .text_size(px(12.))
            .text_color(tm.tx2)
            .child(crate::fechas::larga(fecha, self.textos.ingles))
            .child(
                div()
                    .id("estado-nota")
                    .text_size(px(11.))
                    .py(px(2.))
                    .cursor_pointer()
                    .when(matches!(p.guardado, Guardado::Error(_)), |d| {
                        d.text_color(tm.red)
                    })
                    .child(estado)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.guardar_indice(this.activa, false, cx);
                    })),
            )
            .into_any_element()
    }
    fn estado_editor(&self, cx: &mut Context<Self>) -> AnyElement {
        let tm = self.tema;
        let p = &self.pestanas[self.activa];
        let e = p.editor.read(cx);
        let texto = e.texto();
        if e.documento.nota().is_some() {
            let lineas = e.documento.texto().inicios.len();
            let palabras = texto
                .split_whitespace()
                .filter(|p| *p != "\u{fffc}")
                .count();
            return div()
                .flex_none()
                .pt(px(8.))
                .px(px(8.))
                .flex()
                .items_center()
                .gap(px(12.))
                .text_size(px(11.5))
                .text_color(tm.tx2)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(icono("caracteres", 12., tm.tx2))
                        .child(format!(
                            "{} {}",
                            texto.chars().filter(|c| *c != '\u{fffc}').count(),
                            self.textos.elegir("caracteres", "characters")
                        )),
                )
                .child("·")
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(icono("lista", 12., tm.tx2))
                        .child(format!(
                            "{lineas} {}",
                            self.textos.elegir(
                                if lineas == 1 { "línea" } else { "líneas" },
                                if lineas == 1 { "line" } else { "lines" }
                            )
                        )),
                )
                .child("·")
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(icono("documento-texto", 12., tm.tx2))
                        .child(format!(
                            "{palabras} {}",
                            self.textos.elegir(
                                if palabras == 1 { "palabra" } else { "palabras" },
                                if palabras == 1 { "word" } else { "words" }
                            )
                        )),
                )
                .into_any_element();
        }
        let linea = e.documento.texto().linea_de(e.cursor());
        let columna = texto[e.documento.texto().inicios[linea]..e.cursor()]
            .chars()
            .count()
            + 1;
        let ruta = p
            .origen
            .ruta()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        let mut barra = div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .h(px(30.))
            .px(px(10.))
            .gap(px(8.))
            .border_t_1()
            .border_color(tm.brd)
            .text_size(px(11.))
            .text_color(tm.tx2)
            .child(div().flex_1().min_w_0().truncate().child(ruta))
            .child(format!(
                "{} · {} {} · {} {} · {} {} · {}:{}",
                if e.extension.is_empty() {
                    "txt"
                } else {
                    &e.extension
                },
                texto.chars().count(),
                self.textos.elegir("car.", "chars"),
                e.documento.texto().inicios.len(),
                self.textos.elegir("líneas", "lines"),
                texto.split_whitespace().count(),
                self.textos.elegir("palabras", "words"),
                linea + 1,
                columna
            ));
        if let Origen::Archivo {
            codificacion, eol, ..
        } = &p.origen
        {
            barra = barra
                .child(
                    boton(&tm, "codificacion", codificacion.clone())
                        .text_size(px(11.))
                        .on_click(cx.listener(|this, _, _, cx| {
                            if this.pestanas[this.activa].sucia {
                                this.avisar(
                                    "Guarda los cambios antes de releer con otra codificación",
                                    true,
                                    cx,
                                );
                                return;
                            }
                            let Origen::Archivo { codificacion, .. } =
                                &this.pestanas[this.activa].origen
                            else {
                                return;
                            };
                            let lista = crate::archivos::CODIFICACIONES;
                            let i = lista.iter().position(|c| *c == codificacion).unwrap_or(0);
                            this.recargar(this.activa, Some(lista[(i + 1) % lista.len()]), cx);
                        })),
                )
                .child(
                    boton(&tm, "eol", eol.etiqueta())
                        .text_size(px(11.))
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Origen::Archivo { eol, .. } =
                                &mut this.pestanas[this.activa].origen
                            {
                                *eol = if *eol == FinLinea::Lf {
                                    FinLinea::Crlf
                                } else {
                                    FinLinea::Lf
                                };
                            }
                            this.cambio(this.pestanas[this.activa].id, cx);
                        })),
                );
        }
        barra
            .child(
                boton(&tm, "zoom-menos", "")
                    .child(icono("menos", 14., tm.tx))
                    .on_click(cx.listener(|this, _, w, cx| this.accion("zoom-out", w, cx))),
            )
            .child(
                boton(&tm, "zoom-reset", format!("{}%", self.estado.settings.zoom))
                    .on_click(cx.listener(|this, _, w, cx| this.accion("zoom-reset", w, cx))),
            )
            .child(
                boton(&tm, "zoom-mas", "")
                    .child(icono("mas", 14., tm.tx))
                    .on_click(cx.listener(|this, _, w, cx| this.accion("zoom-in", w, cx))),
            )
            .into_any_element()
    }
    fn pintar_dialogo(&self, cx: &mut Context<Self>) -> AnyElement {
        let tm = self.tema;
        let t = self.textos;
        let d = self.dialogo.as_ref().expect("diálogo visible");
        let (titulo, mensaje, si) = match d {
            Dialogo::Borrar(ruta) if notas::es_documento(ruta) => (
                t.t("biblioteca.borrar"),
                t.elegir(
                    "Se eliminará la copia guardada en Notas.",
                    "The copy stored in Notepad will be deleted.",
                ),
                t.t("notas.borrar.si"),
            ),
            Dialogo::Borrar(_) => (
                t.t("notas.borrar.titulo"),
                t.elegir(
                    "La nota se borrará del disco. No se puede deshacer.",
                    "The note will be deleted from disk. This cannot be undone.",
                ),
                t.t("notas.borrar.si"),
            ),
            Dialogo::Cerrar(_) | Dialogo::Salir => (
                t.elegir("Cambios sin guardar", "Unsaved changes"),
                t.elegir(
                    "Guarda los cambios antes de cerrar.",
                    "Save your changes before closing.",
                ),
                t.elegir("Guardar", "Save"),
            ),
            Dialogo::Recargar(_, _) | Dialogo::Sobrescribir(_) => (
                t.elegir("El archivo cambió en disco", "The file changed on disk"),
                t.elegir(
                    "Revisa la versión del disco antes de continuar.",
                    "Review the disk version before continuing.",
                ),
                if matches!(d, Dialogo::Recargar(..)) {
                    t.elegir("Recargar", "Reload")
                } else {
                    t.elegir("Sobrescribir", "Overwrite")
                },
            ),
        };
        div()
            .absolute()
            .inset_0()
            .bg(tm.scrim)
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .w(px(430.))
                    .p(px(24.))
                    .rounded(px(20.))
                    .bg(tm.card)
                    .shadow(bookos_ui::tema::sombra_modal())
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .child(
                        div()
                            .text_size(px(19.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(titulo),
                    )
                    .child(div().text_size(px(14.)).child(mensaje))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .justify_end()
                            .gap(px(8.))
                            .child(
                                controles::boton(
                                    &tm,
                                    "cancelar-dialogo",
                                    t.elegir("Cancelar", "Cancel"),
                                    EstiloBoton::Secundario,
                                )
                                .on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.dialogo = None;
                                        cx.notify();
                                    },
                                )),
                            )
                            .when(
                                matches!(
                                    d,
                                    Dialogo::Cerrar(_) | Dialogo::Salir | Dialogo::Recargar(..)
                                ),
                                |el| {
                                    el.child(
                                        controles::boton(
                                            &tm,
                                            "descartar",
                                            if matches!(d, Dialogo::Recargar(..)) {
                                                t.elegir("Conservar", "Keep")
                                            } else {
                                                t.elegir("Descartar", "Discard")
                                            },
                                            EstiloBoton::Secundario,
                                        )
                                        .on_click(
                                            cx.listener(|this, _, w, cx| {
                                                this.confirmar(false, w, cx)
                                            }),
                                        ),
                                    )
                                },
                            )
                            .child(
                                controles::boton(
                                    &tm,
                                    "confirmar-dialogo",
                                    si,
                                    if matches!(d, Dialogo::Borrar(_) | Dialogo::Sobrescribir(_)) {
                                        EstiloBoton::Peligro
                                    } else {
                                        EstiloBoton::Primario
                                    },
                                )
                                .on_click(
                                    cx.listener(|this, _, w, cx| this.confirmar(true, w, cx)),
                                ),
                            ),
                    ),
            )
            .with_animation(
                "dialogo",
                Animation::new(bookos_ui::DURACION_DIALOGO),
                |d, t| d.opacity(t),
            )
            .into_any_element()
    }
    fn contenido_editor(&self, amplia: bool, ancho: Pixels, cx: &mut Context<Self>) -> AnyElement {
        let tm = self.tema;
        let nota = self.pestanas[self.activa]
            .editor
            .read(cx)
            .documento
            .nota()
            .is_some();
        let lista = self.lista_compacta && !amplia && !self.ajustes;
        let panel =
            amplia && !self.ajustes && (!self.estado.settings.lista_oculta || self.lista_compacta);
        let margen = px(12.);
        let mut detalle = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(self.barra(amplia, lista, cx));
        if !self.ajustes && self.pestanas.len() > 1 {
            detalle = detalle.child(self.pestanas(cx));
        }
        if self.ajustes {
            detalle = detalle.child(div().flex_1().min_h_0().child(self.pagina_ajustes(cx)));
        } else if lista {
            detalle = detalle.child(self.lista_notas(false, cx));
        } else {
            if self.busqueda_visible {
                detalle = detalle.child(self.barra_busqueda(cx));
            }
            if nota {
                detalle = detalle.child(
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .pb(px(10.))
                        .child(div().flex_1().min_w_0().child(self.formato(cx)))
                        .child(self.boton_icono("borrar-nota", "papelera", "notas.borrar", cx)),
                );
            }
            let mut hoja = div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .bg(tm.card)
                .rounded(px(if nota { 22. } else { 18. }))
                .overflow_hidden()
                .shadow(tm.sombra_reposo());
            if nota {
                hoja = hoja.child(self.cabecera_nota(cx));
            }
            let pestana = &self.pestanas[self.activa];
            let cuerpo = if let Some(html) = &pestana.lectura_html {
                let ancho_lectura = ancho
                    - margen * 2.
                    - if panel {
                        ANCHO_PANEL_NOTAS + margen
                    } else {
                        px(0.)
                    };
                html.pintar(tm, ancho_lectura)
            } else {
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    // Limitar la medida de lectura evita líneas demasiado largas al maximizar.
                    .when(nota, |d| d.max_w(px(760.)).mx_auto())
                    .child(pestana.editor.clone())
                    .into_any_element()
            };
            detalle = detalle.child(hoja.child(cuerpo));
            if let Some(error) = &self.pestanas[self.activa].editor.read(cx).error_imagen {
                detalle = detalle.child(
                    div()
                        .p(px(8.))
                        .text_size(px(12.))
                        .text_color(tm.red)
                        .child(error.clone()),
                );
            }
            if self.estado.settings.show_status && pestana.lectura_html.is_none() {
                detalle = detalle.child(self.estado_editor(cx));
            }
        }
        div()
            .size_full()
            .flex()
            .gap(margen)
            .px(margen)
            .pb(margen)
            .when(panel, |d| d.child(self.lista_notas(true, cx)))
            .child(detalle)
            .into_any_element()
    }
}
impl Render for Vista {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.pestanas.is_empty() {
            self.nueva_nota(w, cx);
        }
        if self.dibujo.is_none() {
            let tema = Tema::para_ventana(&self.estado.theme, w);
            if tema.oscuro != self.tema.oscuro {
                self.tema = tema;
                self.aplicar_ajustes(cx);
            }
        }
        let tm = self.tema;
        let amplia = w.viewport_size().width >= ANCHO_LISTA_LATERAL;
        if self.amplia && !amplia && self.foco_lista.contains_focused(w, cx) {
            self.lista_compacta = true;
        }
        self.amplia = amplia;
        let contenido = if self.dibujo.is_some() {
            self.pagina_dibujo(w.viewport_size(), cx)
        } else {
            let borde = if w.is_fullscreen() { px(0.) } else { px(2.) };
            self.contenido_editor(amplia, w.viewport_size().width - borde, cx)
        };
        let mut capas = Vec::new();
        if let Some(t) = &self.toast {
            capas.push(toast::pintar(t, &tm).into_any_element());
        }
        if self.paleta {
            capas.push(self.panel_atajos(cx));
        }
        if self.dialogo.is_some() {
            capas.push(self.pintar_dialogo(cx));
        }
        div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .font_family(bookos_ui::FUENTE_UI)
            .bg(tm.win)
            .text_color(tm.tx)
            .when(!w.is_fullscreen(), |d| {
                d.rounded(px(20.))
                    .border_1()
                    .border_color(tm.brd)
                    .overflow_hidden()
            })
            .children(
                self.dibujo
                    .is_none()
                    .then(|| self.barra_ventana(w.is_maximized(), cx)),
            )
            .child(div().flex_1().min_h_0().child(contenido))
            .children(capas)
            .children(
                (self.dibujo.is_none() && !w.is_maximized() && !w.is_fullscreen())
                    .then(asas_ventana),
            )
            .id("raiz")
            .track_focus(&self.foco)
            .capture_key_down(cx.listener(Self::teclado))
            .on_key_up(cx.listener(|this, e: &KeyUpEvent, _, _| {
                if !e.keystroke.modifiers.control && !e.keystroke.modifiers.platform {
                    this.mru_ciclo.clear();
                }
            }))
            .on_drop::<ExternalPaths>(cx.listener(|this, rutas: &ExternalPaths, w, cx| {
                if this.dibujo.is_some() {
                    return;
                }
                let id = this.pestanas[this.activa].id;
                for ruta in rutas.paths() {
                    if crate::imagenes::es_imagen(ruta)
                        && this.pestanas[this.activa]
                            .editor
                            .read(cx)
                            .documento
                            .nota()
                            .is_some()
                    {
                        match std::fs::read(ruta) {
                            Ok(bytes) => this.insertar_imagen(id, &bytes, cx),
                            Err(e) => this.avisar(e.to_string(), true, cx),
                        }
                    } else {
                        this.abrir_ruta(ruta.clone(), None, w, cx);
                    }
                }
            }))
    }
}

fn asas_ventana() -> AnyElement {
    let mut asas = div().absolute().inset_0();
    for (borde, cursor) in [
        (ResizeEdge::Top, CursorStyle::ResizeUpDown),
        (ResizeEdge::Bottom, CursorStyle::ResizeUpDown),
        (ResizeEdge::Left, CursorStyle::ResizeLeftRight),
        (ResizeEdge::Right, CursorStyle::ResizeLeftRight),
        (ResizeEdge::TopLeft, CursorStyle::ResizeUpLeftDownRight),
        (ResizeEdge::BottomRight, CursorStyle::ResizeUpLeftDownRight),
        (ResizeEdge::TopRight, CursorStyle::ResizeUpRightDownLeft),
        (ResizeEdge::BottomLeft, CursorStyle::ResizeUpRightDownLeft),
    ] {
        let asa =
            div()
                .absolute()
                .cursor(cursor)
                .on_mouse_down(MouseButton::Left, move |_, w, cx| {
                    cx.stop_propagation();
                    w.start_window_resize(borde);
                });
        asas = asas.child(match borde {
            ResizeEdge::Top => asa.top_0().left(px(8.)).right(px(8.)).h(px(8.)),
            ResizeEdge::Bottom => asa.bottom_0().left(px(8.)).right(px(8.)).h(px(8.)),
            ResizeEdge::Left => asa.left_0().top(px(8.)).bottom(px(8.)).w(px(8.)),
            ResizeEdge::Right => asa.right_0().top(px(8.)).bottom(px(8.)).w(px(8.)),
            ResizeEdge::TopLeft => asa.top_0().left_0().size(px(8.)),
            ResizeEdge::TopRight => asa.top_0().right_0().size(px(8.)),
            ResizeEdge::BottomLeft => asa.bottom_0().left_0().size(px(8.)),
            ResizeEdge::BottomRight => asa.bottom_0().right_0().size(px(8.)),
        });
    }
    asas.into_any_element()
}
