//! Tela Sala do Futuro no formato da original (pedido do Rafael em 25/11/2026: "layout igual ou semelhante à Sala do
//! Futuro, corrigindo os problemas conhecidos"). A original espalha as atividades em vários aplicativos, não mostra na
//! entrada quantas correções esperam e pede vários toques até a turma. Aqui:
//! 1. faixa da Sala do Futuro com as turmas (só nome de turma, nada de estudante);
//! 2. os aplicativos em cartões, como na original, cada um com o número do que falta e a cor da régua;
//! 3. as atividades por turma, as que vencem primeiro no alto, com a barra de correção.
//! Os dados vêm do `ep.json` local (botão Atualizar da tela Corrigir); sem leitura, a tela diz isso.

use leptos::prelude::*;
use leptos::task::spawn_local;
use ordoc_core::visao::{TarefaEpVisao, TarefaSpVisao, VisaoEp};
use serde::Serialize;
use std::collections::BTreeMap;

use crate::ponte::chamar;
use crate::{abrir_portal, cor_regua, Tela};

#[derive(Serialize)]
struct Nada {}

/// Uma atividade de qualquer aplicativo, já com o que interessa para a lista por turma.
struct Atividade {
    app: &'static str,
    titulo: String,
    expira: String,
    feitas: u32,
    total: u32,
    falta: u32,
}

fn de_tarefasp(t: &TarefaSpVisao) -> Atividade {
    let app = match t.tipo.as_str() {
        "redacao" => "Redação Paulista",
        "prova" => "Prova Paulista",
        _ => "Tarefa SP",
    };
    Atividade {
        app,
        titulo: t.titulo.clone(),
        expira: t.expira.clone(),
        feitas: t.entregues.saturating_sub(t.aguardando),
        total: t.entregues,
        falta: t.aguardando,
    }
}

fn de_ep(t: &TarefaEpVisao) -> Atividade {
    let enviados = t.enviados.unwrap_or(t.a_avaliar);
    Atividade {
        app: "Educação Profissional",
        titulo: t.tarefa.clone(),
        expira: String::new(),
        feitas: enviados.saturating_sub(t.a_avaliar),
        total: enviados,
        falta: t.a_avaliar,
    }
}

fn pct(feitas: u32, total: u32) -> f64 {
    if total == 0 {
        100.0
    } else {
        feitas as f64 * 100.0 / total as f64
    }
}

#[component]
pub fn TelaSalaDoFuturo() -> impl IntoView {
    let (dados, set_dados) = signal::<Option<Result<VisaoEp, String>>>(None);
    spawn_local(async move { set_dados.set(Some(chamar::<VisaoEp>("ep", Nada {}).await)) });
    let ir = use_context::<WriteSignal<Tela>>();
    let (aviso, set_aviso) = signal(String::new());
    let corrigir = move |_| {
        if let Some(ir) = ir {
            ir.set(Tela::Corrigir);
        }
    };

    let conteudo = move || {
        let Some(r) = dados.get() else {
            return view! { <p class="explica">"Carregando…"</p> }.into_any();
        };
        let v = match r {
            Ok(v) => v,
            Err(e) => return view! { <p class="erro">{e}</p> }.into_any(),
        };
        let local = v.fonte.starts_with("seus dados");
        // por turma: Tarefa SP traz a turma; na EP a turma está no nome do curso
        let mut turmas: BTreeMap<String, Vec<Atividade>> = BTreeMap::new();
        for t in &v.tarefasp {
            turmas.entry(t.turma.clone()).or_default().push(de_tarefasp(t));
        }
        for t in &v.tarefas {
            // na EP o "curso" é a disciplina com o bimestre ("Redes ... – 4º Bimestre"): fica "Redes ... · 4º Bimestre"
            turmas.entry(t.curso.replace(" – ", " · ")).or_default().push(de_ep(t));
        }
        // cartões dos aplicativos (como na entrada da original), com o que falta
        let mut apps: BTreeMap<&'static str, (u32, u32, u32)> = BTreeMap::new(); // falta, feitas, total
        for a in turmas.values().flatten() {
            let e = apps.entry(a.app).or_default();
            e.0 += a.falta;
            e.1 += a.feitas;
            e.2 += a.total;
        }
        for app in ["Tarefa SP", "Educação Profissional", "Redação Paulista", "Prova Paulista"] {
            apps.entry(app).or_default();
        }
        let mut apps: Vec<(&'static str, (u32, u32, u32))> = apps.into_iter().collect();
        apps.sort_by_key(|(app, (falta, _, total))| (std::cmp::Reverse(*falta), *total == 0, *app));
        let cartoes = apps
            .into_iter()
            .map(|(app, (falta, feitas, total))| {
                let p = pct(feitas, total);
                let vazio = total == 0 && falta == 0;
                let cor = if vazio { "neutro" } else { cor_regua(p) };
                let portal = if app == "Educação Profissional" { "EducacaoProfissional" } else { "SalaDoFuturo" };
                let texto = if vazio {
                    "nenhuma atividade lida".to_owned()
                } else if falta == 0 {
                    format!("{total} entregas, todas corrigidas")
                } else {
                    format!("{falta} esperando correção")
                };
                view! {
                    <article class=format!("sdf-app {cor}")>
                        <header>
                            <strong>{app}</strong>
                            <span class=format!("selo mono {cor}")>{if vazio { "—".to_owned() } else { crate::pecas::pct_com_icone(p) }}</span>
                        </header>
                        <div class=format!("barra {cor}")><div class="barra-cheia" style=format!("width:{}%", if vazio { 0.0 } else { p })></div></div>
                        <span class="sdf-falta">{texto}</span>
                        <div class="sdf-acoes">
                            {(falta > 0).then(|| view! { <button class="botao primario" on:click=corrigir>"Corrigir"</button> })}
                            <button class="botao" on:click=move |_| abrir_portal(portal, None, set_aviso)>"Abrir original"</button>
                        </div>
                    </article>
                }
            })
            .collect::<Vec<_>>();
        let mut nomes_turmas: Vec<String> = v.tarefasp.iter().map(|t| t.turma.clone()).filter(|t| !t.is_empty()).collect();
        nomes_turmas.sort();
        nomes_turmas.dedup();
        let disciplinas_ep = v.tarefas.iter().map(|t| t.curso.as_str()).collect::<std::collections::BTreeSet<_>>().len();
        let chips = nomes_turmas.into_iter().map(|t| view! { <span class="chip">{t}</span> }).collect::<Vec<_>>();
        let lista = turmas
            .into_iter()
            .map(|(turma, mut ativ)| {
                // vence primeiro no alto; sem data (EP) depois; dentro, quem tem mais a corrigir
                ativ.sort_by(|a, b| {
                    (a.expira.is_empty(), a.expira.clone(), std::cmp::Reverse(a.falta))
                        .cmp(&(b.expira.is_empty(), b.expira.clone(), std::cmp::Reverse(b.falta)))
                });
                let falta: u32 = ativ.iter().map(|a| a.falta).sum();
                let feitas: u32 = ativ.iter().map(|a| a.feitas).sum();
                let total: u32 = ativ.iter().map(|a| a.total).sum();
                let p = pct(feitas, total);
                let linhas = ativ
                    .into_iter()
                    .map(|a| {
                        let pa = pct(a.feitas, a.total);
                        let quando = if a.expira.is_empty() { String::new() } else { format!(" · até {}", a.expira) };
                        view! {
                            <li class="sdf-ativ">
                                <span class="sdf-ativ-app">{a.app}{quando}</span>
                                <span class="sdf-ativ-titulo">{a.titulo}</span>
                                <span class=format!("barra {}", cor_regua(pa))><span class="barra-cheia" style=format!("width:{pa:.1}%")></span></span>
                                <span class="mono">{format!("{} de {} corrigidas", a.feitas, a.total)}</span>
                            </li>
                        }
                    })
                    .collect::<Vec<_>>();
                view! {
                    <details class=format!("topico {}", cor_regua(p))>
                        <summary>
                            <span class="topico-nome">{turma}</span>
                            <span class="topico-pct mono">{crate::pecas::pct_com_icone(p)}</span>
                            <span class="barra"><span class="barra-cheia" style=format!("width:{p:.1}%")></span></span>
                            <span class="topico-resumo">{if falta == 0 { "tudo corrigido".to_owned() } else { format!("{falta} esperando correção") }}</span>
                        </summary>
                        <ul class="lista-curta">{linhas}</ul>
                    </details>
                }
            })
            .collect::<Vec<_>>();
        view! {
            <section class="sdf-faixa">
                <strong>"Sala do Futuro · Professor"</strong>
                <span>{if local { format!("suas turmas · {disciplinas_ep} disciplina(s) na EP") } else { v.fonte.clone() }}</span>
                <div class="sdf-turmas">{chips}</div>
            </section>
            <h3 class="sdf-titulo">"Aplicativos"</h3>
            <div class="sdf-grade">{cartoes}</div>
            <h3 class="sdf-titulo">"Atividades por turma e disciplina"</h3>
            {if local { ().into_any() } else {
                view! { <p class="explica">"Ainda sem leitura sua: em Corrigir, toque em Atualizar (o Ordoc entra sozinho pela Sala do Futuro)."</p> }.into_any()
            }}
            {lista}
        }
        .into_any()
    };
    view! {
        <p class="explica">"Como a Sala do Futuro, com o que falta já na entrada. A EP e o Tarefa SP entram por ela, e o Ordoc faz esse caminho sozinho."</p>
        <p class="erro">{move || aviso.get()}</p>
        {conteudo}
        <crate::pacote::CartaoPacote/>
    }
}
