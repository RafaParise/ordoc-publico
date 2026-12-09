//! Faixa "Envios guardados" (fila offline): o que o professor confirmou e ainda não chegou ao portal. Some quando a
//! fila está vazia. A fila anda quando o app abre, quando a internet volta ou quando o app volta à frente, e no
//! "Enviar agora" (nunca sozinha em segundo plano). Mostra só onde, o quê e a situação, nunca dado de aluno.

use leptos::prelude::*;
use leptos::task::spawn_local;
use ordoc_core::visao::VisaoFila;
use serde::Serialize;

use crate::ponte::{chamar, tem_tauri};

#[derive(Serialize)]
struct Enviar {
    forcar: bool,
}

#[derive(Serialize)]
struct Nada {}

#[derive(Serialize)]
struct Id {
    id: i64,
}

fn confirmar(texto: &str) -> bool {
    web_sys::window().and_then(|w| w.confirm_with_message(texto).ok()).unwrap_or(false)
}

const EVENTO: &str = "ordoc-fila";

/// Outra tela guardou algo na fila: a faixa relê (sem enviar; quem enviou acabou de falhar).
pub fn avisar() {
    if let (Some(w), Ok(ev)) = (web_sys::window(), web_sys::Event::new(EVENTO)) {
        let _ = w.dispatch_event(&ev);
    }
}

fn visivel() -> bool {
    web_sys::window().and_then(|w| w.document()).is_none_or(|d| !d.hidden())
}

#[component]
pub fn FaixaFila() -> impl IntoView {
    let fila = RwSignal::new(VisaoFila::default());
    let enviando = RwSignal::new(false);
    let aberta = RwSignal::new(false);
    let enviar = move |forcar: bool| {
        if enviando.get_untracked() || !tem_tauri() {
            return;
        }
        enviando.set(true);
        spawn_local(async move {
            match chamar::<VisaoFila>("fila_enviar", Enviar { forcar }).await {
                Ok(v) => fila.set(v),
                Err(e) => fila.update(|f| f.mensagem = e),
            }
            enviando.set(false);
        });
    };
    // ao abrir o app, quando a internet volta e quando o app volta à frente
    enviar(false);
    let h1 = window_event_listener(leptos::ev::online, move |_| enviar(false));
    let h2 = window_event_listener(leptos::ev::visibilitychange, move |_| {
        if visivel() {
            enviar(false);
        }
    });
    let h3 = window_event_listener_untyped(EVENTO, move |_| {
        spawn_local(async move {
            if let Ok(v) = chamar::<VisaoFila>("fila_ver", Nada {}).await {
                fila.set(v);
            }
        });
    });
    on_cleanup(move || {
        h1.remove();
        h2.remove();
        h3.remove();
    });
    let descartar = move |id: i64| {
        if !confirmar("Descartar este envio? As notas dele não vão ao portal (você pode lançar pelo próprio portal).") {
            return;
        }
        spawn_local(async move {
            match chamar::<VisaoFila>("fila_descartar", Id { id }).await {
                Ok(v) => fila.set(v),
                Err(e) => fila.update(|f| f.mensagem = e),
            }
        });
    };
    let vazia = move || fila.with(|f| f.pendentes == 0 && f.falhas == 0);
    view! {
        <Show when=move || !vazia() || fila.with(|f| !f.mensagem.is_empty() && f.mensagem != "Nada guardado.")>
            <section class="fila" class:fila-falha=move || fila.with(|f| f.falhas > 0)>
                <div class="fila-linha">
                    <strong>
                        {move || fila.with(|f| match (f.pendentes, f.falhas) {
                            (0, 0) => "Envios guardados: nenhum".to_owned(),
                            (p, 0) => format!("{p} envio(s) guardado(s), saem na ordem"),
                            (p, f) => format!("{p} guardado(s), {f} com falha"),
                        })}
                    </strong>
                    <Show when=move || !vazia()>
                        <button disabled=move || enviando.get() on:click=move |_| enviar(true)>
                            {move || if enviando.get() { "Enviando..." } else { "Enviar agora" }}
                        </button>
                        <button class="secundario" on:click=move |_| aberta.update(|a| *a = !*a)>
                            {move || if aberta.get() { "Fechar" } else { "Ver" }}
                        </button>
                    </Show>
                </div>
                <p class="fila-msg">{move || fila.with(|f| f.mensagem.clone())}</p>
                <Show when=move || aberta.get()>
                    <ul class="fila-itens">
                        {move || {
                            fila.with(|f| {
                                f.itens
                                    .iter()
                                    .map(|i| {
                                        let id = i.id;
                                        let erro = i.erro.clone().unwrap_or_default();
                                        view! {
                                            <li>
                                                <span class="fila-onde">{i.onde.clone()}</span>
                                                " · " {i.o_que.clone()} " · " {i.situacao.clone()}
                                                {(i.tentativas > 0).then(|| format!(" · {} tentativa(s)", i.tentativas))}
                                                {(!erro.is_empty()).then(|| view! { <small class="fila-erro">{erro}</small> })}
                                                <button class="secundario" on:click=move |_| descartar(id)>"Descartar"</button>
                                            </li>
                                        }
                                    })
                                    .collect::<Vec<_>>()
                            })
                        }}
                    </ul>
                </Show>
            </section>
        </Show>
    }
}
