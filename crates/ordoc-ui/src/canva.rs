//! Tela Canva Educação (26/11/2026): pedir design à IA do Canva pela IA do Ordoc e abrir cada recurso do Canva aqui
//! dentro, com o login do professor (parceria SEDUC/Canva, 2026-2029). O site original também fica em Portais.
//! O pedido é montado e higienizado no aparelho (`canva_pedido`); levar à IA do Canva (`canva_levar`) abre o Canva e
//! escreve o pedido na caixa, sem enviar: o envio é do professor. Nada aqui lê design ou conta do Canva.

use leptos::prelude::*;
use leptos::task::spawn_local;
use ordoc_core::visao::VisaoPedidoCanva;
use serde::{Deserialize, Serialize};

use crate::abrir_portal;
use crate::pecas::Ajuda;
use crate::ponte::{chamar, copiar};

/// Pedido que a IA do Ordoc ("Entendi: criar um design no Canva") ou o cartão de um documento ("Levar ao Canva")
/// manda para esta tela. Com o estilo (documento), o app monta o ROTEIRO (fase 3 do Estúdio): guia de estilo, textos
/// exatos e espaço das figuras.
#[derive(Clone, Copy)]
pub struct PedidoCanva(pub RwSignal<String>, pub RwSignal<Option<crate::EstiloDoc>>);

/// Recursos do Canva (ícone, nome, endereço). [Certo] endereços conferidos pelo PC em 26/11/2026: os de login vão
/// para /login sem sessão; os de "criar" são as páginas de modelos de cada tipo.
const RECURSOS: [(&str, &str, &str); 15] = [
    ("🤖", "IA do Canva", "https://www.canva.com/ai"),
    ("📁", "Meus designs", "https://www.canva.com/projects"),
    ("🖥️", "Apresentação", "https://www.canva.com/presentations/"),
    ("📝", "Atividade", "https://www.canva.com/create/worksheets/"),
    ("📘", "Plano de aula", "https://www.canva.com/create/lesson-plans/"),
    ("🪧", "Cartaz", "https://www.canva.com/create/posters/"),
    ("📰", "Panfleto e convite", "https://www.canva.com/create/flyers/"),
    ("📊", "Infográfico", "https://www.canva.com/create/infographics/"),
    ("🏅", "Certificado", "https://www.canva.com/create/certificates/"),
    ("🎬", "Vídeo", "https://www.canva.com/video-editor/"),
    ("📄", "Documento", "https://www.canva.com/docs/"),
    ("🧩", "Quadro branco", "https://www.canva.com/whiteboards/"),
    ("🏫", "Tarefas das turmas", "https://www.canva.com/classwork"),
    ("⬆️", "Meus arquivos (Uploads)", "https://www.canva.com/folder/uploads"),
    ("🧰", "Apps do Canva", "https://www.canva.com/apps"),
];

#[derive(Serialize)]
struct Texto {
    texto: String,
}

#[component]
pub fn TelaCanva() -> impl IntoView {
    let (texto, set_texto) = signal(String::new());
    let (pedido, set_pedido) = signal::<Option<Result<VisaoPedidoCanva, String>>>(None);
    let (aviso, set_aviso) = signal(String::new());
    // estilo do documento levado ao Canva (None = pedido livre escrito na caixa)
    let estilo = StoredValue::new(None::<crate::EstiloDoc>);
    let preparar = move || {
        #[derive(Serialize)]
        struct Pedido {
            texto: String,
            estilo: Option<crate::EstiloDoc>,
        }
        let a = Pedido { texto: texto.get_untracked(), estilo: estilo.get_value() };
        set_aviso.set(String::new());
        set_pedido.set(None);
        spawn_local(async move {
            set_pedido.set(Some(chamar("canva_pedido", a).await));
            // o pedido pronto fica abaixo da caixa: leva a tela até ele (A12 deitado: eram 5 rolagens)
            set_timeout(|| crate::ir_para("pedido-canva"), std::time::Duration::from_millis(60));
        });
    };
    // pedido vindo da IA do Ordoc: já prepara (o professor ainda confere antes de levar)
    if let Some(p) = use_context::<PedidoCanva>() {
        let t = p.0.get_untracked();
        if !t.is_empty() {
            p.0.set(String::new());
            estilo.set_value(p.1.get_untracked());
            p.1.set(None);
            set_texto.set(t);
            preparar();
        }
    }
    let levar = move |t: String| {
        copiar(&t);
        set_aviso.set(
            "Abrindo a IA do Canva. Se pedir, entre com o e-mail institucional (botão da Microsoft). No celular o pedido \
             aparece escrito na caixa; confira e toque em enviar no Canva. Ele também está copiado (segure a caixa e Colar)."
                .to_owned(),
        );
        spawn_local(async move {
            if let Err(e) = chamar::<()>("canva_levar", Texto { texto: t }).await {
                set_aviso.set(e);
            }
        });
    };
    let recursos = RECURSOS
        .into_iter()
        .map(|(icone, nome, url)| {
            view! {
                <button class="botao recurso-canva" on:click=move |_| abrir_portal("Canva", Some(url.to_owned()), set_aviso)>
                    <span aria-hidden="true">{icone}</span> " " {nome}
                </button>
            }
        })
        .collect::<Vec<_>>();
    view! {
        <div class="tela-canva">
            <p class="selo-privacidade" role="note">
                <span aria-hidden="true">"🔒"</span>
                "O Canva é online: não ponha nome, nota ou foto de aluno no pedido. Nomes protegidos, CPF, e-mail e RA saem \
                 trocados por marcadores. O Ordoc não guarda senha; só lista os seus designs quando você pede."
            </p>
            <h2>"Pedir à IA do Canva " <Ajuda texto="Escreva o que quer criar (tema, para quem, data e local). O Ordoc reconhece o tipo (slides, cartaz, atividade, certificado...), escreve um pedido bom para a IA do Canva e abre o Canva com o seu login. O envio no Canva é sempre seu."/></h2>
            <div class="pergunta">
                <textarea
                    rows="3"
                    aria-label="O que você quer criar no Canva"
                    placeholder="Ex.: cartaz da feira de ciências, dia 10/12, às 14h, na quadra"
                    prop:value=move || texto.get()
                    on:input=move |ev| set_texto.set(event_target_value(&ev))
                ></textarea>
                <div>
                    <button class="botao primario grande" on:click=move |_| preparar()>"Preparar o pedido"</button>
                </div>
            </div>
            {move || match pedido.get() {
                None => ().into_any(),
                Some(Err(e)) => view! { <p class="erro">{e}</p> }.into_any(),
                Some(Ok(p)) => {
                    let t = p.texto.clone();
                    let atalho = p.atalho.clone();
                    let trocados = (p.trocados > 0).then(|| view! {
                        <p class="meta">{format!("⚠️ {} dado(s) pessoal(is) trocado(s) por marcador. Se o design precisar de um nome (certificado), escreva no próprio Canva.", p.trocados)}</p>
                    });
                    view! {
                        <article id="pedido-canva" class="item entendi">
                            <header><h3>{format!("Pedido para a IA do Canva · {}", p.tipo)}</h3></header>
                            <p class="resposta-ia">{p.texto.clone()}</p>
                            {trocados}
                            <div class="acoes">
                                <button class="botao primario grande" on:click=move |_| levar(t.clone())>"🤖 Levar à IA do Canva"</button>
                                <button class="botao" on:click=move |_| abrir_portal("Canva", Some(atalho.clone()), set_aviso)>
                                    {format!("Modelos de {}", p.tipo)}
                                </button>
                            </div>
                        </article>
                    }
                    .into_any()
                }
            }}
            <p class="meta" role="status">{move || aviso.get()}</p>
            <ContaCanva texto=texto/>
            <h2>"Recursos do Canva"</h2>
            <div class="grade-canva">{recursos}</div>
            <details class="topico">
                <summary><span class="topico-nome">"Do Ordoc para o Canva"</span><span class="meta">"slides e documentos que o Ordoc fez"</span></summary>
                <p>"Os slides (PowerPoint) e documentos (Word) que o Ordoc gera entram no Canva pelo envio de arquivo: abra Meus arquivos e toque em \"Enviar arquivos\". Depois é só editar no Canva."</p>
                <button class="botao" on:click=move |_| abrir_portal("Canva", Some("https://www.canva.com/folder/uploads".to_owned()), set_aviso)>"Abrir Meus arquivos"</button>
            </details>
            <p class="meta">"Canva Educação da rede estadual: parceria SEDUC/Canva de 2026 a 2029, com o e-mail institucional (também pela Sala do Futuro)."</p>
        </div>
    }
}

#[cfg(test)]
mod testes {
    use super::RECURSOS;

    #[test]
    fn recursos_so_no_site_do_canva_e_sem_repetir() {
        let mut urls: Vec<&str> = RECURSOS.iter().map(|r| r.2).collect();
        assert!(urls.iter().all(|u| u.starts_with("https://www.canva.com/")));
        urls.sort_unstable();
        urls.dedup();
        assert_eq!(urls.len(), RECURSOS.len());
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
struct EstadoConta {
    pc: bool,
    #[serde(default)]
    tem_chave: bool,
    conectado: bool,
    #[serde(default)]
    celular: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
struct DesignCanva {
    id: String,
    titulo: String,
    editar: String,
}

#[derive(Serialize)]
struct Nada {}

/// Fase 4 do Estúdio (27/11/2026): a conta do Canva pela Connect API, só no PC. Conectar (login no navegador),
/// ver os designs, baixar em PDF e mandar as figuras exatas do pedido para os Uploads. Nada roda sozinho: cada
/// botão é um pedido ao Canva, um de cada vez.
#[component]
fn ContaCanva(texto: ReadSignal<String>) -> impl IntoView {
    let estado = RwSignal::new(EstadoConta::default());
    let (aviso, set_aviso) = signal(String::new());
    let designs = RwSignal::new(Vec::<DesignCanva>::new());
    let ocupado = RwSignal::new(false);
    let ler_estado = move || {
        spawn_local(async move {
            if let Ok(e) = chamar::<EstadoConta>("canva_conta_estado", Nada {}).await {
                estado.set(e);
            }
        });
    };
    ler_estado();
    let conectar = move |_| {
        ocupado.set(true);
        set_aviso.set("Abrindo o Canva no navegador: entre com a sua conta e toque em Permitir. Depois volte aqui.".into());
        spawn_local(async move {
            match chamar::<String>("canva_conectar", Nada {}).await {
                Ok(m) | Err(m) => set_aviso.set(m),
            }
            ocupado.set(false);
            ler_estado();
        });
    };
    let ver_designs = move |_| {
        ocupado.set(true);
        set_aviso.set("Buscando os seus designs no Canva…".into());
        spawn_local(async move {
            match chamar::<Vec<DesignCanva>>("canva_designs", Nada {}).await {
                Ok(v) => {
                    set_aviso.set(if v.is_empty() { "Nenhum design na conta.".into() } else { format!("{} design(s), do mais recente.", v.len()) });
                    designs.set(v);
                }
                Err(m) => set_aviso.set(m),
            }
            ocupado.set(false);
        });
    };
    let enviar_figuras = move |_| {
        #[derive(Serialize)]
        struct Args {
            texto: String,
        }
        ocupado.set(true);
        set_aviso.set("Enviando as figuras exatas para os seus Uploads do Canva…".into());
        let a = Args { texto: texto.get_untracked() };
        spawn_local(async move {
            match chamar::<String>("canva_enviar_figuras", a).await {
                Ok(m) | Err(m) => set_aviso.set(m),
            }
            ocupado.set(false);
        });
    };
    let chave = RwSignal::new(String::new());
    let guardar_chave = move |_| {
        #[derive(Serialize)]
        struct Args {
            chave: String,
        }
        let a = Args { chave: chave.get_untracked() };
        // a chave não fica na tela depois de enviada
        chave.set(String::new());
        spawn_local(async move {
            match chamar::<String>("canva_guardar_chave", a).await {
                Ok(m) | Err(m) => set_aviso.set(m),
            }
            ler_estado();
        });
    };
    let sair = move |_| {
        spawn_local(async move {
            match chamar::<String>("canva_desconectar", Nada {}).await {
                Ok(m) | Err(m) => set_aviso.set(m),
            }
            designs.set(Vec::new());
            ler_estado();
        });
    };
    let baixar = move |d: DesignCanva| {
        #[derive(Serialize)]
        struct Args {
            id: String,
            titulo: String,
        }
        ocupado.set(true);
        set_aviso.set(format!("Exportando \"{}\" em PDF no Canva…", d.titulo));
        spawn_local(async move {
            match chamar::<String>("canva_baixar_pdf", Args { id: d.id, titulo: d.titulo }).await {
                Ok(m) | Err(m) => set_aviso.set(m),
            }
            ocupado.set(false);
        });
    };
    view! {
        {move || estado.get().pc.then(|| view! {
            <section class="item conta-canva" aria-label="Conta do Canva">
                <header><h2>"Minha conta do Canva " <Ajuda texto="Liga o Ordoc à sua conta do Canva (app Ordoc no portal de desenvolvedores, em rascunho, só para você). Com ela o Ordoc lista os seus designs, baixa em PDF e manda as figuras exatas para os seus Uploads. A chave fica cifrada no aparelho (no PC, no cofre do Windows); o login é seu, no navegador."/></h2></header>
                {move || if estado.get().conectado {
                    view! {
                        <div class="acoes">
                            <button class="botao primario" disabled=move || ocupado.get() on:click=ver_designs>"📁 Ver meus designs"</button>
                            <button class="botao" disabled=move || ocupado.get() on:click=enviar_figuras>"🖼 Enviar as figuras do pedido aos Uploads"</button>
                            <button class="botao" on:click=sair>"Sair da conta"</button>
                        </div>
                    }.into_any()
                } else if estado.get().celular && !estado.get().tem_chave {
                    view! {
                        <ol class="passos-chave">
                            <li>"No Chrome do celular, abra canva.com/developers > Seus apps > Ordoc > Outside Canva > Configuration."</li>
                            <li>"Toque em Generate secret e em Copiar (a chave começa com cnvca)."</li>
                            <li>"Cole aqui e toque em Guardar. Ela fica cifrada neste celular; nunca vai para o PC, o Univo ou a IA."</li>
                        </ol>
                        <div class="acoes">
                            <input type="password" autocomplete="off" aria-label="Chave do app Ordoc no Canva"
                                placeholder="Chave do app (cnvca...)"
                                prop:value=move || chave.get()
                                on:input=move |ev| chave.set(event_target_value(&ev))/>
                            <button class="botao primario" on:click=guardar_chave>"Guardar a chave"</button>
                        </div>
                    }.into_any()
                } else {
                    view! {
                        <div class="acoes">
                            <button class="botao primario grande" disabled=move || ocupado.get() on:click=conectar>"🔗 Conectar ao Canva"</button>
                        </div>
                    }.into_any()
                }}
                <p class="meta" role="status">{move || aviso.get()}</p>
                <ul class="lista-designs">
                    {move || designs.get().into_iter().map(|d| {
                        let d2 = d.clone();
                        let url = d.editar.clone();
                        view! {
                            <li>
                                <span>{d.titulo.clone()}</span>
                                " "
                                <button class="botao" disabled=move || ocupado.get() on:click=move |_| baixar(d2.clone())>"⬇ PDF"</button>
                                {(!url.is_empty()).then(|| view! {
                                    <button class="botao" on:click=move |_| abrir_portal("Canva", Some(url.clone()), set_aviso)>"Abrir"</button>
                                })}
                            </li>
                        }
                    }).collect::<Vec<_>>()}
                </ul>
            </section>
        })}
    }
}
