//! Cartão "PC e celular": liga o Ordoc do PC e o do celular do mesmo professor por um canal cifrado, com poucos toques
//! (pedido de 21/11/2026: digitar o endereço era complicado). O PC toca em "Parear com o celular" e mostra um QR; o
//! celular toca em "Ler o QR do PC". Os dois mostram um código de 6 dígitos: só se for IGUAL o professor confirma.

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::{Deserialize, Serialize};

use crate::ponte::{chamar, ouvir};

#[derive(Serialize)]
struct Nada {}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
struct Pendente {
    nome: String,
    codigo: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
struct ParVisao {
    device_id: String,
    nome: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Default)]
struct VisaoPareamento {
    este_aparelho: String,
    meu_id: String,
    enderecos: Vec<String>,
    porta: u16,
    pares: Vec<ParVisao>,
    pendente: Option<Pendente>,
    /// Celular: o endereço do PC que funcionou da última vez.
    #[serde(default)]
    ultimo_pc: String,
    /// PC: recebe a fila do celular sozinho enquanto o app está aberto.
    #[serde(default)]
    recebendo_sempre: bool,
    /// PC: o que a última recepção automática fez (só contagens).
    #[serde(default)]
    ultima_recepcao: String,
}

#[component]
pub fn CartaoPareamento() -> impl IntoView {
    let visao = RwSignal::new(VisaoPareamento::default());
    let situacao = RwSignal::new(String::new());
    let ocupado = RwSignal::new(false);
    let endereco = RwSignal::new(String::new());
    let recarregar = move || {
        spawn_local(async move {
            match chamar::<VisaoPareamento>("p2p_visao", Nada {}).await {
                Ok(v) => {
                    // o celular já vem com o endereço do PC que funcionou da última vez (não digita de novo)
                    if !v.ultimo_pc.is_empty() && endereco.try_with_untracked(String::is_empty).unwrap_or(false) {
                        let _ = endereco.try_set(v.ultimo_pc.clone());
                    }
                    let _ = visao.try_set(v);
                }
                Err(e) => {
                    let _ = situacao.try_set(e);
                }
            }
        });
    };
    recarregar();
    // PC com a recepção automática: cada fila que chega atualiza o cartão
    ouvir("fila-recebida", move |v| {
        if let Some(t) = v.as_str() {
            let _ = situacao.try_set(t.to_owned());
        }
        recarregar();
    });

    let trocar = move |cmd: &'static str, args: serde_json::Value, aviso: &'static str| {
        ocupado.set(true);
        situacao.set(aviso.to_owned());
        spawn_local(async move {
            let r = chamar::<Pendente>(cmd, args).await;
            let _ = ocupado.try_set(false);
            match r {
                Ok(_) => {
                    let _ = situacao.try_set(String::new());
                }
                Err(e) => {
                    let _ = situacao.try_set(e);
                }
            }
            recarregar();
        });
    };
    let esperar = move |_| trocar("p2p_esperar", serde_json::json!({}), "Esperando o celular (até 2 minutos)…");
    let ler_qr = move |_| trocar("p2p_ler_qr", serde_json::json!({}), "Aponte a câmera para o QR que o PC mostra…");
    // PC: o QR com o endereço deste PC (Tailscale primeiro: vale também com o celular em outra rede)
    let qr = RwSignal::new(String::new());
    Effect::new(move |_| {
        let v = visao.get();
        if v.este_aparelho == "celular" || v.enderecos.is_empty() {
            return;
        }
        let e = format!("{}:{}", v.enderecos[0], v.porta);
        spawn_local(async move {
            if let Ok(svg) = chamar::<String>("p2p_qr", serde_json::json!({ "endereco": e })).await {
                let _ = qr.try_set(svg);
            }
        });
    });
    let discar = move |_| {
        let args = serde_json::json!({ "endereco": endereco.get_untracked() });
        trocar("p2p_discar", args, "Procurando o PC…");
    };
    let simples = move |cmd: &'static str, args: serde_json::Value| {
        spawn_local(async move {
            let r = chamar::<serde_json::Value>(cmd, args).await;
            let _ = situacao.try_set(match r {
                Ok(serde_json::Value::String(m)) => m,
                Ok(_) => String::new(),
                Err(e) => e,
            });
            recarregar();
        });
    };

    // Passar/receber a fila: o celular entrega ao PC a chamada e o que ficou guardado offline
    let fila_cmd = move |cmd: &'static str, args: serde_json::Value, aviso: &'static str| {
        ocupado.set(true);
        situacao.set(aviso.to_owned());
        spawn_local(async move {
            let r = chamar::<String>(cmd, args).await;
            let _ = ocupado.try_set(false);
            let _ = situacao.try_set(r.unwrap_or_else(|e| e));
        });
    };
    let alternar_sempre = move |_| {
        let ligar = !visao.get_untracked().recebendo_sempre;
        spawn_local(async move {
            let r = chamar::<String>("p2p_receber_sempre", serde_json::json!({ "ligar": ligar })).await;
            let _ = situacao.try_set(r.unwrap_or_else(|e| e));
            recarregar();
        });
    };
    let receber = move |_| fila_cmd("p2p_receber_fila", serde_json::json!({}), "Esperando o celular passar a fila (até 2 minutos)…");
    let passar = move |_| {
        let args = serde_json::json!({ "endereco": endereco.get_untracked() });
        fila_cmd("p2p_passar_fila", args, "Passando a fila ao PC…");
    };

    let pendente = move || {
        visao.get().pendente.map(|p| {
            view! {
                <div class="pareamento-codigo">
                    <p>{format!("Código com \u{201c}{}\u{201d}:", p.nome)}</p>
                    <p class="mono codigo-grande">{p.codigo.clone()}</p>
                    <p class="meta">"Confira que o OUTRO aparelho mostra exatamente este número. Se for diferente, "
                        "cancele: alguém pode estar no meio da rede."</p>
                    <button class="botao" on:click=move |_| simples("p2p_confirmar", serde_json::json!({}))>
                        "É o mesmo número: confirmar"</button>
                    <button class="botao" on:click=move |_| simples("p2p_cancelar", serde_json::json!({}))>"Cancelar"</button>
                </div>
            }
        })
    };
    let acao = move || {
        let v = visao.get();
        if v.pendente.is_some() {
            return ().into_any();
        }
        if v.este_aparelho == "celular" {
            let pareado = !v.pares.is_empty();
            view! {
                <div class="pareamento-acoes">
                    {pareado.then(|| view! {
                        <button class="botao primario" disabled=move || ocupado.get() on:click=passar>"Passar a fila ao PC"</button>
                    })}
                    <button class=if pareado { "botao" } else { "botao primario" } disabled=move || ocupado.get() on:click=ler_qr>
                        {if pareado { "Parear de novo (ler o QR do PC)" } else { "Ler o QR do PC" }}
                    </button>
                    <details>
                        <summary>"Sem câmera? Digitar o endereço"</summary>
                        <div class="campo-data">
                            <input type="text" maxlength="100" inputmode="url" placeholder="ex.: 100.64.0.7:47821"
                                prop:value=move || endereco.get()
                                on:input=move |ev| endereco.set(event_target_value(&ev)) />
                            <button class="botao" disabled=move || ocupado.get() || endereco.get().trim().is_empty() on:click=discar>"Parear"</button>
                        </div>
                    </details>
                </div>
            }
            .into_any()
        } else {
            let sem_rede = v.enderecos.is_empty();
            view! {
                <div class="pareamento-acoes">
                    <button class="botao primario" disabled=move || ocupado.get() on:click=esperar>"Parear com o celular"</button>
                    {move || (ocupado.get() && !qr.get().is_empty()).then(|| view! {
                        <div class="qr" inner_html=qr.get()></div>
                        <p class="meta">"No celular: Início > PC e celular > \"Ler o QR do PC\"."</p>
                    })}
                    {sem_rede.then(|| view! { <p class="meta">"Sem rede local agora: ligue o Wi-Fi ou a Tailscale."</p> })}
                    {(!v.pares.is_empty() && !v.recebendo_sempre).then(|| view! {
                        <button class="botao" disabled=move || ocupado.get() on:click=receber>"Receber a fila do celular"</button>
                    })}
                    <details>
                        <summary>"Mais opções"</summary>
                        <p class="meta">{format!("Endereço deste PC: {}", if sem_rede { "—".to_owned() } else { format!("{}:{}", v.enderecos.join(" ou "), v.porta) })}</p>
                        {(!v.pares.is_empty()).then(|| {
                            let (rotulo, explica) = if v.recebendo_sempre {
                                ("Parar de receber sozinho", "Este PC recebe a fila do celular sozinho enquanto o Ordoc está aberto.")
                            } else {
                                ("Receber sozinho com o app aberto", "Ligado, o celular passa a fila sem você tocar no PC (vale ao reabrir).")
                            };
                            view! {
                                <p class="meta">{explica}</p>
                                <button class="botao" on:click=alternar_sempre>{rotulo}</button>
                            }
                        })}
                        {(!v.ultima_recepcao.is_empty()).then(|| view! {
                            <p class="meta">"Última recepção: "{v.ultima_recepcao.clone()}</p>
                        })}
                    </details>
                </div>
            }
            .into_any()
        }
    };
    let pares = move || {
        let l = visao.get().pares;
        if l.is_empty() {
            return view! { <p class="meta">"Nenhum aparelho pareado ainda."</p> }.into_any();
        }
        let itens = l
            .into_iter()
            .map(|p| {
                let id = p.device_id.clone();
                view! {
                    <li>
                        {p.nome.clone()}" "<span class="mono meta">{p.device_id.chars().take(8).collect::<String>()}</span>" "
                        <button class="botao" on:click=move |_| simples("p2p_remover", serde_json::json!({ "deviceId": id.clone() }))>
                            "Desparear"</button>
                    </li>
                }
            })
            .collect_view();
        view! { <ul class="marcos">{itens}</ul> }.into_any()
    };

    // já pareado: o cartão vira uma linha com a ação principal; o resto fica recolhido (Início curto no celular em pé)
    let pareado = move || !visao.get().pares.is_empty() && visao.get().pendente.is_none();
    view! {
        <article class="item" id="cartao-pareamento">
            <header>
                <h3>{move || if pareado() {
                    format!("PC e celular: pareado com {}", visao.get().pares.iter().map(|p| p.nome.clone()).collect::<Vec<_>>().join(", "))
                } else {
                    "PC e celular".to_owned()
                }}</h3>
            </header>
            {move || (!pareado()).then(|| view! {
                <p class="explica">
                    "A chamada feita no celular chega ao PC por um canal cifrado. Pareie uma vez: no PC toque em "
                    "\"Parear com o celular\" e, no celular, em \"Ler o QR do PC\"; confirme o mesmo número nos dois."
                </p>
            })}
            {pendente}
            {acao}
            <details>
                <summary>"Aparelhos pareados"</summary>
                <span class="mono meta">{move || format!("este aparelho: {}", visao.get().meu_id)}</span>
                {pares}
            </details>
            <p class="meta">{move || situacao.get()}</p>
        </article>
    }
}
