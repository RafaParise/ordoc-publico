//! "Meus concursos": o professor toca em "Vou me inscrever" numa oportunidade (ou acompanha outro concurso, de
//! prefeitura ou banca), marca o estado da inscrição e as datas pelo calendário, e o Ordoc conta os dias: os próximos
//! prazos aparecem no Painel e, faltando 3 dias ou menos, em destaque. "Pôr na agenda" gera os lembretes.
//! Fica só no aparelho; a inscrição e o pagamento são sempre do professor, no site oficial.

use leptos::prelude::*;
use leptos::task::spawn_local;
use ordoc_core::concursos::{ConcursoAcompanhado, EstadoInscricao, Marco, VisaoConcursos};
use ordoc_core::visao::OportunidadeVisao;
use serde::Serialize;

use crate::ponte::chamar;
use crate::preencher::data_br;

#[derive(Serialize)]
struct Nada {}

#[derive(Serialize)]
struct ArgsSalvar {
    concurso: ConcursoAcompanhado,
}

#[derive(Serialize)]
struct ArgsRemover {
    id: String,
}

/// Estado compartilhado da lista (a tela de Oportunidades e o "Vou me inscrever" usam o mesmo).
pub type Estado = RwSignal<Option<Result<VisaoConcursos, String>>>;

pub fn novo_estado() -> Estado {
    let e: Estado = RwSignal::new(None);
    carregar(e);
    // o vigia do formulário marcou "Cadastrado" sozinho: a lista se atualiza
    crate::ponte::ouvir("concursos-mudou", move |_| carregar(e));
    e
}

pub fn carregar(estado: Estado) {
    spawn_local(async move {
        let r = chamar::<VisaoConcursos>("concursos", Nada {}).await;
        // a tela pode ter fechado antes de a resposta chegar: escrever em sinal descartado não derruba nada
        let _ = estado.try_set(Some(r));
    });
}

pub fn gravar(estado: Estado, c: ConcursoAcompanhado, aviso: RwSignal<String>) {
    spawn_local(async move {
        match chamar::<VisaoConcursos>("concurso_salvar", ArgsSalvar { concurso: c }).await {
            Ok(v) => {
                let _ = estado.try_set(Some(Ok(v)));
                let _ = aviso.try_set(String::new());
            }
            Err(e) => {
                let _ = aviso.try_set(e);
            }
        }
    });
}

fn remover(estado: Estado, id: String, aviso: RwSignal<String>) {
    spawn_local(async move {
        match chamar::<VisaoConcursos>("concurso_remover", ArgsRemover { id }).await {
            Ok(v) => {
                let _ = estado.try_set(Some(Ok(v)));
            }
            Err(e) => {
                let _ = aviso.try_set(e);
            }
        }
    });
}

/// O concurso a acompanhar a partir de uma oportunidade da lista.
pub fn de_oportunidade(o: &OportunidadeVisao) -> ConcursoAcompanhado {
    ConcursoAcompanhado {
        id: if o.link.is_empty() { format!("lista:{}", o.titulo) } else { o.link.clone() },
        titulo: o.titulo.chars().take(200).collect(),
        orgao: o.orgao.chars().take(200).collect(),
        link: o.link.clone(),
        inscricao_ate: o.fim.clone(),
        taxa: o.taxa.chars().take(60).collect(),
        ..Default::default()
    }
}

/// Já está na lista?
pub fn acompanha(estado: Estado, id: &str) -> bool {
    estado.with(|e| matches!(e, Some(Ok(v)) if v.itens.iter().any(|c| c.id == id)))
}

pub fn vou_me_inscrever(estado: Estado, o: &OportunidadeVisao, aviso: RwSignal<String>) {
    gravar(estado, de_oportunidade(o), aviso);
}

/// "faltam 21 dias", "é amanhã", "é HOJE".
pub fn quando(dias: i64) -> String {
    match dias {
        0 => "é HOJE".to_owned(),
        1 => "é amanhã".to_owned(),
        n => format!("faltam {n} dias"),
    }
}

fn linha_marco(m: &Marco) -> impl IntoView {
    let classe = if m.urgente { "marco urgente" } else { "marco" };
    view! {
        <li class=classe>
            <b>{format!("{} — {}", m.o_que, quando(m.dias))}</b>
            <span class="meta">{format!(" {} · {}", data_br(&m.data), m.titulo)}</span>
        </li>
    }
}

/// Cartão do Painel: os 3 próximos prazos (some se não houver nenhum).
#[component]
pub fn CartaoPrazos() -> impl IntoView {
    let estado = novo_estado();
    move || match estado.get() {
        Some(Ok(v)) if !v.marcos.is_empty() => {
            let urgente = v.marcos.iter().any(|m| m.urgente);
            let primeiros = v.marcos.iter().take(3).map(linha_marco).collect_view();
            view! {
                <article class=if urgente { "item vencendo" } else { "item" }>
                    <header>
                        <h3>"Concursos: próximos prazos"</h3>
                    </header>
                    <ul class="marcos">{primeiros}</ul>
                    <p class="meta">"Mude o estado e as datas em Oportunidades > Meus concursos."</p>
                </article>
            }
            .into_any()
        }
        _ => ().into_any(),
    }
}

fn data_campo(rotulo: &'static str, valor: Option<String>, ao_mudar: impl Fn(Option<String>) + 'static) -> impl IntoView {
    view! {
        <label class="campo-data">
            <span>{rotulo}</span>
            <input
                type="date"
                prop:value=valor.unwrap_or_default()
                on:change=move |ev| {
                    let v = event_target_value(&ev);
                    ao_mudar(if v.is_empty() { None } else { Some(v) })
                }
            />
        </label>
    }
}

fn cartao_concurso(c: ConcursoAcompanhado, estado: Estado, aviso: RwSignal<String>) -> impl IntoView {
    let tipo = c.tipo.clone();
    let trabalho = tipo == "trabalho_em_prova";
    let chips = EstadoInscricao::do_tipo(&tipo)
        .iter()
        .copied()
        .map(|e| {
            let rot = e.rotulo_no(&tipo);
            let base = c.clone();
            let sel = c.estado == e;
            view! {
                <button class="chip" class:sel=sel on:click=move |_| {
                    let mut n = base.clone();
                    n.estado = e;
                    gravar(estado, n, aviso);
                }>
                    {rot}
                </button>
            }
        })
        .collect_view();
    let (b1, b2, b3, b4) = (c.clone(), c.clone(), c.clone(), c.clone());
    let id = c.id.clone();
    let mut meta = Vec::new();
    if !c.orgao.is_empty() {
        meta.push(c.orgao.clone());
    }
    if !c.taxa.is_empty() {
        meta.push(format!("taxa: {}", c.taxa));
    }
    if let Some(d) = &c.inscrito_em {
        meta.push(format!("cadastro enviado em {}", data_br(d)));
    }
    let selo = c.estado.rotulo_no(&tipo);
    let tipo_rot = ordoc_core::visao::FichaOportunidadeVisao::rotulo_do_tipo(if tipo.is_empty() { "concurso" } else { &tipo });
    let resumo = c.resumo.clone();
    let tem_resumo = !resumo.is_empty();
    let linhas_resumo = resumo.into_iter().map(|r| view! { <li>{r}</li> }).collect_view();
    let prazos = c.prazos.clone();
    let tem_prazos = !prazos.is_empty();
    let linhas_prazos = prazos
        .into_iter()
        .map(|p| view! { <li>{format!("{} {}", data_br(&p.data), p.o_que)}</li> })
        .collect_view();
    view! {
        <article class="item">
            <header>
                <h3>{c.titulo.clone()}</h3>
                <span class="selo">{selo}</span>
            </header>
            <p class="meta">{format!("{tipo_rot}{}{}", if meta.is_empty() { "" } else { " · " }, meta.join(" · "))}</p>
            <div class="chips">{chips}</div>
            {tem_resumo.then(|| view! {
                <details>
                    <summary>"O que é, quanto paga e regras"</summary>
                    <ul class="lista-curta">{linhas_resumo}</ul>
                </details>
            })}
            {tem_prazos.then(|| view! {
                <details>
                    <summary>"Prazos lidos do formulário"</summary>
                    <ul class="marcos">{linhas_prazos}</ul>
                    <p class="meta">"Confira no texto original: o Ordoc leu as datas das frases."</p>
                </details>
            })}
            <details>
                <summary>"Datas e cargo"</summary>
                {data_campo(if trabalho { "Último dia do cadastro" } else { "Último dia de inscrição" }, c.inscricao_ate.clone(), move |d| {
                    let mut n = b1.clone();
                    n.inscricao_ate = d;
                    gravar(estado, n, aviso);
                })}
                {(!trabalho).then(|| data_campo("Vencimento do boleto", c.pagamento_ate.clone(), move |d| {
                    let mut n = b2.clone();
                    n.pagamento_ate = d;
                    gravar(estado, n, aviso);
                }))}
                {data_campo(if trabalho { "Dia de trabalhar" } else { "Dia da prova" }, c.prova_em.clone(), move |d| {
                    let mut n = b3.clone();
                    n.prova_em = d;
                    gravar(estado, n, aviso);
                })}
                <label class="campo-data">
                    <span>"Cargo ou código (opcional)"</span>
                    <input
                        type="text"
                        maxlength="120"
                        prop:value=c.cargo.clone()
                        on:change=move |ev| {
                            let mut n = b4.clone();
                            n.cargo = event_target_value(&ev);
                            gravar(estado, n, aviso);
                        }
                    />
                </label>
                <button class="botao" on:click=move |_| remover(estado, id.clone(), aviso)>"Parar de acompanhar"</button>
            </details>
        </article>
    }
}

/// Seção "Meus concursos" da tela de Oportunidades.
#[component]
pub fn MeusConcursos(estado: Estado, aviso: RwSignal<String>) -> impl IntoView {
    let (titulo_novo, set_titulo_novo) = signal(String::new());
    let (link_novo, set_link_novo) = signal(String::new());
    let (agenda, set_agenda) = signal(String::new());
    let adicionar = move |_| {
        let titulo = titulo_novo.get_untracked().trim().to_owned();
        if titulo.is_empty() {
            aviso.set("Escreva o nome do concurso (ex.: Prefeitura de Praia Grande, Professor III).".into());
            return;
        }
        let link = link_novo.get_untracked().trim().to_owned();
        let c = ConcursoAcompanhado {
            id: if link.is_empty() { format!("manual:{titulo}") } else { link.clone() },
            titulo,
            link,
            ..Default::default()
        };
        gravar(estado, c, aviso);
        set_titulo_novo.set(String::new());
        set_link_novo.set(String::new());
    };
    let por_na_agenda = move |_| {
        set_agenda.set("Gerando a agenda…".into());
        spawn_local(async move {
            let r = chamar::<String>("concursos_agenda", Nada {}).await;
            let _ = set_agenda.try_set(r.unwrap_or_else(|e| e));
        });
    };
    let corpo = move || match estado.get() {
        None => view! { <p class="carregando">"Carregando…"</p> }.into_any(),
        Some(Err(e)) => view! { <p class="erro">{e}</p> }.into_any(),
        Some(Ok(v)) if v.itens.is_empty() => view! {
            <p class="explica">
                "Toque em \"Vou me inscrever\" num concurso da lista (ou acompanhe outro abaixo): o Ordoc guarda o "
                "prazo, conta os dias até a prova e avisa no Painel."
            </p>
        }
        .into_any(),
        Some(Ok(v)) => {
            let marcos = v.marcos.iter().take(5).map(linha_marco).collect_view();
            let cartoes = v.itens.into_iter().map(|c| cartao_concurso(c, estado, aviso)).collect_view();
            let tem_marcos = !v.marcos.is_empty();
            view! {
                {tem_marcos.then(|| view! { <ul class="marcos">{marcos}</ul> })}
                <div class="lista">{cartoes}</div>
                {tem_marcos.then(|| view! {
                    <button class="botao" on:click=por_na_agenda>"Pôr na agenda (lembrete 3 dias e 1 dia antes)"</button>
                    <p class="meta">{move || agenda.get()}</p>
                })}
            }
            .into_any()
        }
    };
    view! {
        <h2>"Meus concursos"</h2>
        {corpo}
        <details>
            <summary>"Acompanhar outro concurso (prefeitura, banca…)"</summary>
            <label class="campo-data">
                <span>"Nome do concurso"</span>
                <input type="text" maxlength="200" prop:value=move || titulo_novo.get()
                    on:input=move |ev| set_titulo_novo.set(event_target_value(&ev)) />
            </label>
            <label class="campo-data">
                <span>"Link do edital (opcional)"</span>
                <input type="url" maxlength="400" prop:value=move || link_novo.get()
                    on:input=move |ev| set_link_novo.set(event_target_value(&ev)) />
            </label>
            <button class="botao" on:click=adicionar>"Acompanhar"</button>
        </details>
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn quando_fala_como_gente() {
        assert_eq!(quando(0), "é HOJE");
        assert_eq!(quando(1), "é amanhã");
        assert_eq!(quando(66), "faltam 66 dias");
    }
}
