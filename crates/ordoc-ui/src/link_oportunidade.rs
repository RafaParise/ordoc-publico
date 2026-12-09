//! "Recebeu um link?" (25/11/2026): o professor cola o link de uma oportunidade que chegou pelo WhatsApp ou
//! e-mail (formulário do Google: fiscal de vestibulinho, aplicador, curso). O Ordoc lê a página pública e mostra,
//! ANTES do cadastro, o que é, quem organiza, quanto paga, as datas, as regras e quais dados pessoais o formulário
//! vai pedir. "Abrir para me cadastrar" guarda em Meus concursos e abre o formulário no navegador do Ordoc; ao
//! enviar, o Ordoc marca "Cadastrado" sozinho (ele só olha o endereço da página, nunca o que foi digitado).

use leptos::prelude::*;
use leptos::task::spawn_local;
use ordoc_core::concursos::EstadoInscricao;
use ordoc_core::visao::FichaOportunidadeVisao;
use serde::Serialize;

use crate::concursos::{self, Estado};
use crate::ponte::chamar;
use crate::preencher::data_br;

/// Link que chegou pelo "Compartilhar > Ordoc" e ainda não foi mostrado (a seção pega e esvazia).
#[derive(Clone, Copy)]
pub struct LinkRecebido(pub RwSignal<Option<String>>);

#[derive(Serialize)]
struct ArgsLink {
    link: String,
}

fn abrir(link: String, aviso: RwSignal<String>) {
    spawn_local(async move {
        if let Err(e) = chamar::<()>("abrir_oportunidade", ArgsLink { link }).await {
            let _ = aviso.try_set(e);
        }
    });
}

fn ficha_view(f: FichaOportunidadeVisao, meus: Estado, aviso: RwSignal<String>) -> impl IntoView {
    let fechado = !f.aceitando;
    let golpe = f.alerta_golpe.clone();
    let tem_golpe = !golpe.is_empty();
    let valores = f.valores.clone();
    let tem_valores = !valores.is_empty();
    let datas = f.datas.clone();
    let tem_datas = !datas.is_empty();
    let avisos = f.avisos.clone();
    let tem_avisos = !avisos.is_empty();
    let sensiveis = f.sensiveis.clone();
    let campos = f.campos.clone();
    let n_campos = campos.len();
    let (fa, fb, fc) = (f.clone(), f.clone(), f.clone());
    let id = f.link.clone();
    let id2 = id.clone();
    let ja_acompanha = move || concursos::acompanha(meus, &id);
    let (situacao, set_situacao) = signal(String::new());
    view! {
        <article class=if fechado || tem_golpe { "item vencendo" } else { "item" }>
            <header>
                <h3>{f.titulo.clone()}</h3>
                <span class="selo">{f.tipo_rotulo.clone()}</span>
            </header>
            {fechado.then(|| view! { <p class="erro">"Este formulário não está aceitando respostas (encerrado)."</p> })}
            {tem_golpe.then(|| view! {
                <p class="erro">
                    {format!("CUIDADO: o formulário pede {}. Nenhum cadastro sério pede isso: não preencha.", golpe.join(" e "))}
                </p>
            })}
            {f.organizador.clone().map(|o| view! { <p class="meta">{format!("Quem organiza: {o}")}</p> })}
            {tem_valores.then(|| view! {
                <h4>"Quanto paga"</h4>
                <ul class="lista-curta">{valores.into_iter().map(|v| view! { <li>{v}</li> }).collect_view()}</ul>
            })}
            {tem_datas.then(|| view! {
                <h4>"Datas"</h4>
                <ul class="marcos">
                    {datas.into_iter().map(|d| view! {
                        <li>
                            <b>{format!("{} — {}", data_br(&d.data), d.o_que)}</b>
                            <details>
                                <summary>"de onde saiu"</summary>
                                <p class="meta">{d.frase}</p>
                            </details>
                        </li>
                    }).collect_view()}
                </ul>
            })}
            {tem_avisos.then(|| view! {
                <h4>"Atenção"</h4>
                <ul class="lista-curta">{avisos.into_iter().map(|a| view! { <li>{a}</li> }).collect_view()}</ul>
            })}
            <h4>"O formulário vai pedir"</h4>
            <p class="meta">
                {if sensiveis.is_empty() {
                    format!("{n_campos} perguntas, sem documento nem dado bancário.")
                } else {
                    format!("{n_campos} perguntas, entre elas: {}. Tenha à mão antes de abrir.", sensiveis.join(", "))
                }}
            </p>
            <details>
                <summary>{format!("Ver as {n_campos} perguntas")}</summary>
                <ol class="lista-curta">{campos.into_iter().map(|c| view! { <li>{c}</li> }).collect_view()}</ol>
            </details>
            <details>
                <summary>"Texto completo do formulário"</summary>
                <p class="explica">{f.descricao.clone()}</p>
            </details>
            <p class="meta mono">{format!("vai para {}", f.destino)}</p>
            <div class="acoes">
                <button class="botao primario" disabled=fechado || tem_golpe on:click=move |_| {
                    concursos::gravar(meus, fa.para_acompanhar(EstadoInscricao::Interessado), aviso);
                    abrir(fa.link.clone(), aviso);
                    set_situacao.set("Formulário aberto. Quando você enviar, o Ordoc marca \"Cadastrado\" sozinho em Meus concursos.".into());
                }>
                    "Abrir para me cadastrar"
                </button>
                " "
                <button class="botao" disabled=move || concursos::acompanha(meus, &id2) on:click=move |_| {
                    concursos::gravar(meus, fb.para_acompanhar(EstadoInscricao::Interessado), aviso);
                    set_situacao.set("Guardado em Meus concursos (ainda sem cadastro).".into());
                }>
                    {move || if ja_acompanha() { "Acompanhando ✓" } else { "Só acompanhar" }}
                </button>
                " "
                <button class="botao" on:click=move |_| {
                    concursos::gravar(meus, fc.para_acompanhar(EstadoInscricao::Inscrito), aviso);
                    set_situacao.set("Marcado como cadastrado em Meus concursos.".into());
                }>
                    "Já me cadastrei"
                </button>
            </div>
            <p class="meta">{move || situacao.get()}</p>
        </article>
    }
}

/// Seção "Recebeu um link?" da tela de Oportunidades.
#[component]
pub fn EntenderLink(meus: Estado, aviso: RwSignal<String>) -> impl IntoView {
    let (link, set_link) = signal(String::new());
    let ficha = RwSignal::new(None::<Result<FichaOportunidadeVisao, String>>);
    let (lendo, set_lendo) = signal(false);
    let ler = move || {
        let l = link.get_untracked().trim().to_owned();
        if l.is_empty() {
            ficha.set(Some(Err("Cole o link que você recebeu (WhatsApp, e-mail).".into())));
            return;
        }
        set_lendo.set(true);
        spawn_local(async move {
            let r = chamar::<FichaOportunidadeVisao>("ler_oportunidade_link", ArgsLink { link: l }).await;
            let _ = ficha.try_set(Some(r));
            let _ = set_lendo.try_set(false);
        });
    };
    let entender = move |_| ler();
    // veio pelo "Compartilhar > Ordoc": o professor já escolheu este link, então a leitura começa sozinha (uma vez)
    if let Some(recebido) = use_context::<LinkRecebido>() {
        Effect::new(move |_| {
            let Some(l) = recebido.0.get() else { return };
            recebido.0.set(None);
            set_link.set(l);
            ler();
            if let Some(el) = web_sys::window().and_then(|w| w.document()).and_then(|d| d.get_element_by_id("oportunidade-link")) {
                el.scroll_into_view();
            }
        });
    }
    view! {
        <h2 id="oportunidade-link">"Recebeu um link?"</h2>
        <p class="explica">
            "Cole o link de um cadastro (fiscal de vestibulinho, aplicador, curso, seleção) e o Ordoc explica o que é, "
            "quanto paga, as datas e o que vão pedir, antes de você se cadastrar."
        </p>
        <label class="campo-data">
            <span>"Link"</span>
            <input type="url" inputmode="url" autocomplete="off" autocapitalize="off" spellcheck="false"
                maxlength="600" placeholder="https://forms.gle/..." prop:value=move || link.get()
                on:input=move |ev| set_link.set(event_target_value(&ev)) />
        </label>
        <button class="botao" disabled=move || lendo.get() on:click=entender>
            {move || if lendo.get() { "Lendo…" } else { "Entender a oportunidade" }}
        </button>
        {move || match ficha.get() {
            None => ().into_any(),
            Some(Err(e)) => view! { <p class="erro">{e}</p> }.into_any(),
            Some(Ok(f)) => ficha_view(f, meus, aviso).into_any(),
        }}
    }
}
