//! Interface do Ordoc (Leptos CSR). Só desenha o que os comandos do back devolvem
//! (`ordoc_core::visao`); não acessa rede, banco nem disco. Nada aqui escreve em portal: as ações
//! abrem a janela do portal oficial, e quem confirma é o professor.

mod cadastro;
mod canva;
mod concursos;
mod correcao;
mod diario;
mod foto_chamada;
mod documentos;
mod fechamento;
mod fila;
mod link_oportunidade;
mod pacote;
mod planos;
mod sala_futuro;
mod notas;
pub(crate) mod pareamento;
mod pecas;
mod pilares;
mod pei;
mod ponte;
mod relatorio;
mod relatorio_turmas;
mod preencher;
mod tarefas;

use leptos::prelude::*;
use leptos::task::spawn_local;
use ordoc_core::visao::{
    EncontroVisao, ItemPainelVisao, ProgressoVisao, SemanaVisao, Urgencia, VisaoDuvida, VisaoEfape,
    VisaoEntender, VisaoEstadoIa, VisaoPainel, VisaoPedido, VisaoPedidos, VisaoPonte, VisaoEp, VisaoPresenca, VisaoCaixa, VisaoOportunidades, VisaoReunioes, VisaoAtribuicao, VisaoContracheques, VisaoBonus,
    VisaoPortalAlunos, VisaoTelemetria,
};
use serde::{Deserialize, Serialize};

use ponte::{chamar, copiar};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tela {
    Painel,
    Diario,
    Pedidos,
    Ia,
    Efape,
    Portais,
    Ep,
    Corrigir,
    Oportunidades,
    PainelAlunos,
    RelatorioAluno,
    Notas,
    Revisar,
    Sed,
    SalaDoFuturo,
    Outlook,
    OneDrive,
    SouSp,
    OutrosSistemas,
    Planos,
    Canva,
    /// As IAs (27/11/2026): IA do Ordoc, Univo e IA do Canva num lugar só.
    Ias,
    // telas dos pilares (redesign de 26/11/2026): cartões que levam às telas acima
    PilarAulas,
    PilarAlunos,
    PilarCarreira,
    PilarPortais,
}

/// Item do menu. O menu é POR SISTEMA (pedido de 21/11/2026): cada sistema oficial com o ponto do login ao lado e as
/// funções que o Ordoc já tem dele logo abaixo (recuadas).
struct ItemMenu {
    tela: Tela,
    nome: &'static str,
    dica: &'static str,
    /// Portal do ponto de login ao lado do nome ("" = nenhum).
    portal: &'static str,
    sub: bool,
}

const fn item(tela: Tela, nome: &'static str, dica: &'static str, portal: &'static str, sub: bool) -> ItemMenu {
    ItemMenu { tela, nome, dica, portal, sub }
}

impl Tela {
    const MENU: [ItemMenu; 25] = [
        item(Tela::Painel, "Hoje", "o que falta para ficar 100% e os prazos", "", false),
        item(Tela::Ia, "IA do Ordoc", "peça em português", "", false),
        item(Tela::Planos, "Planos e aulas", "recuperação, compensação e aula de última hora, do escopo oficial", "", true),
        item(Tela::Sed, "SED", "Secretaria Escolar Digital: Diário de Classe, Professor Presente e frequência", "Sed", false),
        item(Tela::Diario, "Diário de Classe", "chamada e registro das aulas, num toque", "", true),
        item(Tela::Notas, "Frequência e risco", "faltas por número da chamada e quem está em risco", "", true),
        item(Tela::SalaDoFuturo, "Sala do Futuro", "a EP e o Tarefa SP entram por ela", "SalaDoFuturo", false),
        item(Tela::Corrigir, "Corrigir (EP e Tarefa SP)", "as tarefas com envio esperando nota; um envio por vez, lança com o seu sim", "", true),
        item(Tela::Efape, "AVA-EFAPE e Multiplica", "semanas da formação, vídeo flutuante, encontros", "AvaEfape", false),
        item(Tela::Pedidos, "Fala.SP", "protocolos, respostas e réplicas", "FalaSp", false),
        item(Tela::Outlook, "Outlook @professor", "e-mails de órgãos oficiais, para não perder resposta", "Outlook", false),
        item(Tela::OneDrive, "OneDrive da escola", "documentação da escola (Avaliação 360) e PEI", "OneDrive", false),
        item(Tela::Canva, "Canva Educação", "IA do Canva, apresentações, atividades e cartazes, com o seu login", "Canva", false),
        item(Tela::Ias, "IAs", "IA do Ordoc, Univo e IA do Canva: o que cada uma faz e onde abrir", "", false),
        item(Tela::SouSp, "SOU SP", "holerite, férias e vida funcional", "SouSp", false),
        item(Tela::PainelAlunos, "Painel do aluno", "um link cifrado por aluno: o que fez e o que falta", "", false),
        item(Tela::RelatorioAluno, "Relatório do aluno", "tudo o que um estudante fez e o que falta, pronto para copiar", "", false),
        item(Tela::Oportunidades, "Oportunidades", "concursos, seleções, aplicação de provas, atribuição", "", false),
        item(Tela::OutrosSistemas, "Outros sistemas", "Diário Oficial, Atendimento, Portalnet (GDAE), Escola Total (Super BI) e Intranet", "", false),
        item(Tela::Portais, "Portais (sites originais)", "navegue no site oficial dentro do Ordoc, sem instalar o app de cada um", "", false),
        item(Tela::Revisar, "Diagnóstico", "o que o app fez e o que falhou", "", false),
        item(Tela::PilarAulas, "Aulas e Diário", "Diário, SED, frequência, Sala do Futuro e correção", "", false),
        item(Tela::PilarAlunos, "Alunos e Docs", "planos, painel e relatório do aluno, documentos da escola", "", false),
        item(Tela::PilarCarreira, "Carreira e Formação", "EFAPE, Fala.SP, Outlook, SOU SP e oportunidades", "", false),
        item(Tela::PilarPortais, "Portais e Ajustes", "sites oficiais, outros sistemas e modo técnico", "", false),
    ];

    /// Os portais de cada tela (id, nome): o selo do login e o botão do site original no topo.
    fn portais(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Tela::Sed | Tela::Diario | Tela::Notas => &[("Sed", "SED")],
            Tela::SalaDoFuturo | Tela::Ep | Tela::Corrigir => &[("SalaDoFuturo", "Sala do Futuro"), ("EducacaoProfissional", "Educação Profissional")],
            Tela::Efape => &[("AvaEfape", "AVA-EFAPE")],
            Tela::Pedidos => &[("FalaSp", "Fala.SP")],
            Tela::Outlook => &[("Outlook", "Outlook")],
            Tela::OneDrive => &[("OneDrive", "OneDrive da escola")],
            Tela::Canva => &[("Canva", "Canva Educação")],
            Tela::SouSp => &[("SouSp", "SOU SP")],
            _ => &[],
        }
    }

    /// O id da tela (o mesmo do `do_id`; os pilares e a IA usam o da tela principal do assunto). Os atalhos da IA
    /// por tela (`ordoc_core::atalhos`) usam este id.
    pub(crate) fn id(self) -> &'static str {
        match self {
            Tela::Painel | Tela::PilarAulas | Tela::PilarAlunos | Tela::PilarCarreira | Tela::PilarPortais => "painel",
            Tela::Diario => "diario",
            Tela::Pedidos => "pedidos",
            Tela::Ia => "ia",
            Tela::Efape => "efape",
            Tela::Portais => "portais",
            Tela::Ep | Tela::Corrigir => "corrigir",
            Tela::Oportunidades => "oportunidades",
            Tela::PainelAlunos => "painel-alunos",
            Tela::RelatorioAluno => "relatorio-aluno",
            Tela::Notas => "notas",
            Tela::Revisar => "revisar",
            Tela::Sed => "sed",
            Tela::SalaDoFuturo => "sala-do-futuro",
            Tela::Outlook => "outlook",
            Tela::OneDrive => "onedrive",
            Tela::SouSp => "sousp",
            Tela::OutrosSistemas => "outros-sistemas",
            Tela::Planos => "planos",
            Tela::Canva => "canva",
            Tela::Ias => "ias",
        }
    }

    fn do_id(id: &str) -> Option<Tela> {
        Some(match id {
            "painel" => Tela::Painel,
            "diario" => Tela::Diario,
            "pedidos" => Tela::Pedidos,
            "ia" => Tela::Ia,
            "efape" => Tela::Efape,
            "portais" => Tela::Portais,
            "ep" => Tela::Corrigir, // Entregas e Corrigir viraram uma tela só (21/11/2026)
            "corrigir" => Tela::Corrigir,
            "oportunidades" => Tela::Oportunidades,
            "painel-alunos" => Tela::PainelAlunos,
            "relatorio-aluno" => Tela::RelatorioAluno,
            "notas" => Tela::Notas,
            "revisar" => Tela::Revisar,
            "sed" => Tela::Sed,
            "sala-do-futuro" => Tela::SalaDoFuturo,
            "outlook" => Tela::Outlook,
            "onedrive" => Tela::OneDrive,
            "sousp" => Tela::SouSp,
            "outros-sistemas" => Tela::OutrosSistemas,
            "planos" => Tela::Planos,
            "canva" => Tela::Canva,
            "ias" => Tela::Ias,
            _ => return None,
        })
    }
}

#[derive(Serialize)]
struct Nada {}

/// Carrega um comando sem argumentos num sinal (None = carregando).
fn carregar<T>(cmd: &'static str) -> ReadSignal<Option<Result<T, String>>>
where
    T: for<'de> Deserialize<'de> + Send + Sync + 'static,
{
    let (s, set) = signal(None);
    spawn_local(async move { set.set(Some(chamar::<T>(cmd, Nada {}).await)) });
    s
}

fn abrir_portal(portal: &str, url: Option<String>, aviso: WriteSignal<String>) {
    abrir_portal_modo(portal, url, true, aviso);
}

/// Só o login (fora da tela Portais): terminou, o Ordoc volta sozinho; já logado, o site nem aparece.
fn entrar_no_portal(portal: &str, aviso: WriteSignal<String>) {
    abrir_portal_modo(portal, None, false, aviso);
}

fn abrir_portal_modo(portal: &str, url: Option<String>, navegar: bool, aviso: WriteSignal<String>) {
    #[derive(Serialize)]
    struct Args {
        portal: String,
        url: Option<String>,
        navegar: bool,
    }
    let args = Args {
        portal: portal.to_owned(),
        url,
        navegar,
    };
    spawn_local(async move {
        match chamar::<()>("abrir_portal", args).await {
            Ok(()) => aviso.set(String::new()),
            Err(e) => aviso.set(e),
        }
    });
}

fn aviso_fonte(fonte: String) -> impl IntoView {
    let exemplo = !fonte.starts_with("seus dados");
    view! { <p class="fonte" class:exemplo=exemplo>"Fonte: " {fonte}</p> }
}

fn barra(p: &ProgressoVisao) -> impl IntoView {
    let pct = p.percentual.clamp(0.0, 100.0);
    view! {
        <div class="area">
            <div class="area-topo">
                <span>{p.rotulo.clone()}</span>
                <span class="mono">{format!("{}/{} · {:.0}%", p.encerradas, p.total, pct)}</span>
            </div>
            <div class=format!("barra {}", cor_regua(pct))><div class="barra-cheia" style=format!("width:{pct:.1}%")></div></div>
        </div>
    }
}

// ---------------------------------------------------------------------------------------------
// Painel
// ---------------------------------------------------------------------------------------------

fn classe_urgencia(u: Urgencia) -> &'static str {
    match u {
        Urgencia::Vencido => "item vencido",
        Urgencia::Vencendo => "item vencendo",
        Urgencia::Bloqueia => "item bloqueia",
        Urgencia::Normal => "item",
    }
}

fn item_painel(i: ItemPainelVisao) -> impl IntoView {
    let travada = (!i.travada_por.is_empty()).then(|| {
        view! { <p class="travada">"Travada por: " {i.travada_por.join("; ")}</p> }
    });
    let detalhe = (!i.detalhe.is_empty()).then(|| view! { <p class="detalhe">{i.detalhe.clone()}</p> });
    let protocolos = i
        .protocolos
        .iter()
        .map(|p| view! { <li class="mono">{p.clone()}</li> })
        .collect::<Vec<_>>();
    view! {
        <article class=classe_urgencia(i.urgencia)>
            <header>
                <h3>{i.titulo.clone()}</h3>
                <span class="selo">{i.prioridade.clone()}</span>
            </header>
            <p class="meta">{format!("{} · {} · {}", i.area, i.sistema, i.estado)}</p>
            {detalhe}
            <p class="acao">"Próximo passo: " {i.acao.clone()}</p>
            <ul class="protocolos">{protocolos}</ul>
            {travada}
        </article>
    }
}

/// A tela do Ordoc que resolve uma pendência, pelo nome do sistema que o painel mostra (`ordoc_core::visao`). Sistema
/// sem tela própria (canal da escola, por exemplo) fica sem botão: o texto do próximo passo diz o que fazer.
fn tela_do_sistema(sistema: &str) -> Option<Tela> {
    Some(match sistema {
        "SED / Professor Presente" | "Atribuição online" | "Suporte da SED" => Tela::Sed,
        "Diário (Sala do Futuro)" => Tela::Diario,
        "Fala SP" => Tela::Pedidos,
        "SOU SP" => Tela::SouSp,
        "EFAPE" => Tela::Efape,
        "GDAE" => Tela::OutrosSistemas,
        "Plataforma EP" | "Tarefa SP" => Tela::Corrigir,
        _ => return None,
    })
}

/// "Seu próximo passo (1 de N)": uma pendência por vez (a mais urgente primeiro), com UM botão que leva à tela certa
/// e as setas para ver a seguinte. Só navega: nada é enviado a portal daqui.
#[component]
fn ProximoPasso(itens: Vec<ItemPainelVisao>) -> impl IntoView {
    let n = itens.len();
    let itens = StoredValue::new(itens);
    let i = RwSignal::new(0usize);
    let ir = use_context::<WriteSignal<Tela>>();
    view! {
        <section class="proximo-passo" aria-live="polite">
            <h2>{move || format!("Seu próximo passo ({} de {n})", i.get() + 1)}</h2>
            {move || {
                let item = itens.with_value(|v| v.get(i.get()).cloned());
                item.map(|it| {
                    let destino = tela_do_sistema(&it.sistema);
                    let nome = it.sistema.clone();
                    view! {
                        {item_painel(it)}
                        {destino.map(|t| view! {
                            <button class="botao primario grande" on:click=move |_| { if let Some(ir) = ir { ir.set(t); } }>
                                {format!("Resolver em {nome}")}
                            </button>
                        })}
                    }
                })
            }}
            <Show when=move || { n > 1 }>
                <div class="passo-setas">
                    <button class="botao" disabled=move || i.get() == 0 on:click=move |_| i.update(|x| *x = x.saturating_sub(1))>
                        "‹ Anterior"
                    </button>
                    <button class="botao" disabled=move || { i.get() + 1 >= n } on:click=move |_| i.update(|x| *x = (*x + 1).min(n - 1))>
                        "Próximo ›"
                    </button>
                </div>
            </Show>
        </section>
    }
}

/// Cor da régua (pedido de 25/11/2026): vermelho até 49%, amarelo até 99%, verde só em 100%.
/// Cor de toda barra de progresso do app: vermelho abaixo de 50%, amarelo até 99,9%, verde em 100% (barra e número
/// com a mesma cor; pedido do Rafael em 25/11/2026).
pub(crate) fn cor_regua(pct: f64) -> &'static str {
    if pct >= 99.95 {
        "regua-verde"
    } else if pct >= 50.0 {
        "regua-amarela"
    } else {
        "regua-vermelha"
    }
}

/// Início = a RÉGUA do professor (25/11/2026): o percentual geral em cima e um tópico por área, que abre ao tocar e
/// mostra as pendências daquela área com o próximo passo. Área que não tem nada pendente nas leituras aparece verde,
/// com o aviso de que vale para o que foi lido.
fn regua_view(v: VisaoPainel) -> impl IntoView {
    let pct = v.geral.percentual.clamp(0.0, 100.0);
    let total = v.geral.total;
    let feitas = v.geral.encerradas;
    // Ordem pedida em 25/11/2026 (app simples, para quem não é da área): primeiro o que fazer agora, depois as áreas
    // com pendência (a mais atrasada primeiro) e, no fim, o que já está em dia.
    // "Seu próximo passo (1 de N)" (redesign v2, fase 3): um item por vez, o mais urgente primeiro, com um botão
    let passos: Vec<ItemPainelVisao> = {
        let urgente = |i: &ItemPainelVisao| matches!(i.urgencia, Urgencia::Vencido | Urgencia::Vencendo | Urgencia::Bloqueia);
        let mut u: Vec<_> = v.agenda.iter().filter(|i| urgente(i)).cloned().collect();
        u.extend(v.agenda.iter().filter(|i| !urgente(i)).cloned());
        u
    };
    let tem_urgentes = !passos.is_empty();
    let mut areas: Vec<_> = v.areas.iter().collect();
    areas.sort_by(|a, b| a.percentual.partial_cmp(&b.percentual).unwrap_or(std::cmp::Ordering::Equal));
    let em_dia: Vec<String> = areas
        .iter()
        .filter(|a| a.percentual >= 99.95 && !v.agenda.iter().any(|i| i.area == a.rotulo))
        .map(|a| a.rotulo.clone())
        .collect();
    let tem_em_dia = !em_dia.is_empty();
    let em_dia_view = em_dia.into_iter().map(|r| view! { <li>"✓ " {r}</li> }).collect::<Vec<_>>();
    let mut topicos = Vec::new();
    for a in areas.into_iter().filter(|a| a.percentual < 99.95 || v.agenda.iter().any(|i| i.area == a.rotulo)) {
        let p = a.percentual.clamp(0.0, 100.0);
        let itens: Vec<ItemPainelVisao> = v.agenda.iter().filter(|i| i.area == a.rotulo).cloned().collect();
        let n = itens.len();
        let urgente = itens.iter().any(|i| matches!(i.urgencia, Urgencia::Vencido | Urgencia::Vencendo));
        let lista = itens.into_iter().map(item_painel).collect::<Vec<_>>();
        let rotulo = a.rotulo.clone();
        topicos.push(view! {
            <details class=format!("topico {}", cor_regua(p))>
                <summary>
                    <span class="topico-nome">{rotulo}{urgente.then(|| view! { <span class="selo urgente">"prazo perto"</span> })}</span>
                    <span class="topico-pct mono">{crate::pecas::pct_com_icone(p)}</span>
                    <span class="barra"><span class="barra-cheia" style=format!("width:{p:.1}%")></span></span>
                    <span class="meta">{if n == 0 { format!("{}/{} resolvidas", a.encerradas, a.total) } else { format!("{n} pendência(s) · {}/{} resolvidas", a.encerradas, a.total) }}</span>
                </summary>
                <div class="lista">{lista}</div>
            </details>
        });
    }
    let topicos_vazio = topicos.is_empty();
    // pendência sem área conhecida (não deveria acontecer): não some da tela
    let soltas: Vec<_> =
        v.agenda.iter().filter(|i| !v.areas.iter().any(|a| a.rotulo == i.area)).cloned().map(item_painel).collect();
    let tem_soltas = !soltas.is_empty();
    let cadeias = v.cadeias.into_iter().map(|c| view! { <li>{c.join(" → ")}</li> }).collect::<Vec<_>>();
    let tem_cadeias = !cadeias.is_empty();
    let frase = if total == 0 {
        "Nada pendente nas leituras. Toque em \"Atualizar tudo\" para conferir de novo.".to_owned()
    } else if pct >= 99.95 {
        "Tudo resolvido no que o Ordoc leu.".to_owned()
    } else {
        format!("{} de {} itens resolvidos. Toque numa área para ver o que falta.", feitas, total)
    };
    view! {
        {aviso_fonte(v.fonte)}
        <section class=format!("regua {}", cor_regua(pct)) id="inicio-resumo">
            <div class="regua-topo">
                <strong>"Você está em dia com"</strong>
                <span class="regua-num mono">{format!("{pct:.0}%")}</span>
            </div>
            // medidor acessível (v2): o leitor de tela anuncia o número e a frase
            <div class="barra grossa" role="meter" aria-valuemin="0" aria-valuemax="100" aria-valuenow=format!("{pct:.0}")
                aria-label=format!("Você está em dia com {pct:.0}%")>
                <div class="barra-cheia" style=format!("width:{pct:.1}%")></div>
            </div>
            <p class="meta" aria-live="polite">{frase}{format!(" · hoje {}", v.hoje)}</p>
        </section>
        <Show when=move || tem_urgentes>
            <ProximoPasso itens=passos.clone()/>
        </Show>
        <Show when=move || !topicos_vazio>
            <h2>"O que ainda falta, por área"</h2>
        </Show>
        <div class="topicos grade-apps" id="inicio-acoes">{topicos}</div>
        <Show when=move || tem_em_dia>
            <h2>"Já está em dia"</h2>
        </Show>
        <ul class="em-dia">{em_dia_view}</ul>
        <Show when=move || tem_soltas>
            <h2>"Outras pendências"</h2>
        </Show>
        <div class="lista">{soltas}</div>
        <Show when=move || tem_cadeias>
            <h2>"Uma coisa trava a outra"</h2>
        </Show>
        <ul class="cadeias">{cadeias}</ul>
    }
}

#[allow(dead_code)]
fn painel_view(v: VisaoPainel) -> impl IntoView {
    let pct = v.geral.percentual.clamp(0.0, 100.0);
    let areas = v.areas.iter().map(barra).collect::<Vec<_>>();
    let agenda = v.agenda.into_iter().map(item_painel).collect::<Vec<_>>();
    let cadeias = v
        .cadeias
        .into_iter()
        .map(|c| view! { <li>{c.join(" → ")}</li> })
        .collect::<Vec<_>>();
    let tem_cadeias = !cadeias.is_empty();
    view! {
        {aviso_fonte(v.fonte)}
        <section class="resumo" id="inicio-resumo">
            <div class="anel" style=format!("--pct:{pct:.1}")>
                <span class="anel-num">{format!("{pct:.0}%")}</span>
                <span class="anel-txt">"regularizado"</span>
            </div>
            <div class="areas">{areas}</div>
        </section>
        <h2 id="inicio-acoes">{format!("Próximas ações ({}) · hoje {}", agenda.len(), v.hoje)}</h2>
        <div class="lista">{agenda}</div>
        <Show when=move || tem_cadeias>
            <h2>"Cadeias de bloqueio"</h2>
        </Show>
        <ul class="cadeias">{cadeias}</ul>
    }
}

#[component]
fn TelaPainel() -> impl IntoView {
    // "Atualizar tudo" lê os portais em segundo plano; no fim, os cartões recarregam (se a tela ainda estiver aberta)
    let (versao, set_versao) = signal(0u32);
    let fundo = expect_context::<tarefas::Tarefas>();
    let lendo_tudo = fundo.rodando(&["atualizar_tudo"]);
    let atualizar_tudo = move |_| {
        fundo.rodar::<String>(
            "Atualizar tudo",
            "Começando (um portal por vez)",
            Tela::Painel,
            "atualizar_tudo",
            String::clone,
            move |_| set_versao.update(|v| *v += 1),
        );
    };
    let ir = use_context::<WriteSignal<Tela>>();
    let corpo = move || {
        versao.track();
        let dados = carregar::<VisaoPainel>("painel");
        let painel = move || match dados.get() {
            None => view! { <p class="carregando">"Carregando o painel…"</p> }.into_any(),
            Some(Err(e)) => view! { <p class="erro">{e}</p> }.into_any(),
            Some(Ok(v)) => regua_view(v).into_any(),
        };
        view! {
            {painel}
            <concursos::CartaoPrazos/>
        }
    };
    view! {
        // faixa de Hoje (v2, fase 3): o login de todos e os três atalhos num lugar só; a explicação fica no "( ? )"
        <section class="faixa-hoje">
            <EntrarEmTodos/>
            <div class="atalhos-linha">
                <button class="botao primario" disabled=move || lendo_tudo.get() on:click=atualizar_tudo>
                    {move || if lendo_tudo.get() { "Atualizando tudo…" } else { "Atualizar tudo" }}
                </button>
                <button class="botao" on:click=move |_| { if let Some(ir) = ir { ir.set(Tela::Diario); } }>"Diário de hoje"</button>
                <button class="botao" on:click=move |_| { if let Some(ir) = ir { ir.set(Tela::Sed); } }>"Professor Presente"</button>
                <pecas::Ajuda texto="\"Atualizar tudo\" lê os sistemas um por vez, em segundo plano, e a régua se refaz no fim. \"Entrar em todos\" abre cada sistema só para o login e passa para o próximo sozinho."/>
            </div>
        </section>
        {corpo}
    }
}

/// Documentação da escola (Avaliação 360): plano, registro, registro adaptado e PEI na pasta do OneDrive da escola.
#[component]
fn CartaoDocumentacao() -> impl IntoView {
    use ordoc_core::documentacao::VisaoDocumentacao;
    let (dados, set_dados) = signal::<Option<Result<VisaoDocumentacao, String>>>(None);
    let (pasta_escola, set_pasta_escola) = signal(String::new());
    let (dentro, set_dentro) = signal(String::new());
    let recarregar = move || {
        spawn_local(async move {
            let r = chamar::<VisaoDocumentacao>("documentacao", Nada {}).await;
            if let Ok(v) = &r {
                set_pasta_escola.set(v.pasta.clone());
                set_dentro.set(v.dentro.clone());
            }
            set_dados.set(Some(r));
        })
    };
    recarregar();
    let fundo = expect_context::<tarefas::Tarefas>();
    let atualizando = fundo.rodando(&["atualizar_documentacao"]);
    let (situacao, set_situacao) = signal(String::new());
    let fundo_ = expect_context::<tarefas::Tarefas>();
    let salvar = move |_: ()| {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Args {
            pasta_escola: String,
            dentro: String,
        }
        let a = Args { pasta_escola: pasta_escola.get_untracked(), dentro: dentro.get_untracked() };
        spawn_local(async move {
            match chamar::<()>("documentacao_salvar", a).await {
                Ok(()) => {
                    // escolheu a pasta: já confere sozinho (nada de mais um toque)
                    set_situacao.set(tarefas::EM_FUNDO.to_owned());
                    fundo_.rodar::<String>("Documentação da escola", "Lendo a pasta da escola (só nomes de arquivo)…", Tela::OneDrive, "atualizar_documentacao", String::clone, move |r| match r {
                        Ok(m) => {
                            set_situacao.set(m);
                            recarregar();
                        }
                        Err(e) => set_situacao.set(e),
                    });
                }
                Err(e) => set_situacao.set(e),
            }
        });
    };
    let atualizar = move |_| {
        set_situacao.set(tarefas::EM_FUNDO.to_owned());
        fundo.rodar::<String>("Documentação da escola", "Lendo a pasta da escola (só nomes de arquivo, um pedido por vez)…", Tela::OneDrive, "atualizar_documentacao", String::clone, move |r| match r {
            Ok(m) => {
                set_situacao.set(m);
                recarregar();
            }
            Err(e) => set_situacao.set(e),
        });
    };
    let corpo = move || match dados.get() {
        Some(Ok(v)) => match v.conferencia {
            Some(c) => {
                let linhas = c
                    .linhas
                    .iter()
                    .map(|l| {
                        let faltas = l
                            .faltas
                            .iter()
                            .map(|f| {
                                let o: Vec<&str> = f.falta.iter().map(|t| t.nome()).collect();
                                format!("S{}: {}", f.semana, o.join(", "))
                            })
                            .collect::<Vec<_>>()
                            .join(" · ");
                        let texto = if faltas.is_empty() { "completo".to_owned() } else { faltas };
                        view! { <li>{format!("{} {} — {}/{} semanas: {texto}", l.turma, l.componente, l.completas, l.semanas)}</li> }
                    })
                    .collect::<Vec<_>>();
                let pei = if c.pei_por_turma.is_empty() {
                    "nenhum PEI encontrado".to_owned()
                } else {
                    c.pei_por_turma.iter().map(|(t, n)| format!("{t}: {n}")).collect::<Vec<_>>().join(", ")
                };
                view! {
                    <p class="detalhe">{format!("{:.1}% completo · {} documentos · conferido em {}", c.percentual, c.documentos_lidos, v.atualizado)}</p>
                    <ul>{linhas}</ul>
                    <p class="meta">{format!("PEI por turma: {pei}. Cada estudante elegível precisa do seu.")}</p>
                }
                .into_any()
            }
            None => view! { <p class="meta">"Ainda não conferido."</p> }.into_any(),
        },
        Some(Err(e)) => view! { <p class="erro">{e}</p> }.into_any(),
        None => ().into_any(),
    };
    view! {
        <article class="item">
            <header>
                <h3>"Documentação da escola (Avaliação 360)"</h3>
                <button class="botao" on:click=atualizar disabled=move || atualizando.get()>
                    {move || if atualizando.get() { "Conferindo…" } else { "Conferir a pasta" }}
                </button>
            </header>
            // a pasta escolhida com toques (21/11/2026: digitar o nome de duas pastas era confuso)
            <p class="meta">
                {move || if pasta_escola.get().is_empty() {
                    "Pasta da escola: ainda não escolhida.".to_owned()
                } else {
                    let d = dentro.get();
                    format!("Pasta da escola: {}{}", pasta_escola.get(), if d.is_empty() { String::new() } else { format!(" / {d}") })
                }}
            </p>
            <EscolherPasta ao_escolher=Callback::new(move |(raiz, resto): (String, String)| {
                set_pasta_escola.set(raiz);
                set_dentro.set(resto);
                salvar(());
            })/>
            {corpo}
            <p class="meta">{move || situacao.get()}</p>
            <p class="meta">"Só os nomes dos arquivos são lidos; nada é aberto. Para fazer o que falta: Aulas Práticas (plano semanal, registro e registro adaptado) e o modelo de PEI."</p>
        </article>
    }
}

/// Escolher a pasta da escola no OneDrive com toques: as pastas de "Compartilhados comigo", depois as subpastas;
/// "Usar esta pasta" devolve (pasta compartilhada, caminho de dentro). Os nomes ficam só na tela.
#[component]
fn EscolherPasta(ao_escolher: Callback<(String, String)>) -> impl IntoView {
    #[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
    struct PastaV {
        nome: String,
        drive_id: String,
        id: String,
    }
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Args {
        drive_id: Option<String>,
        id: Option<String>,
    }
    let aberto = RwSignal::new(false);
    let caminho = RwSignal::new(Vec::<PastaV>::new());
    let lista = RwSignal::new(Vec::<PastaV>::new());
    let lendo = RwSignal::new(false);
    let erro = RwSignal::new(String::new());
    let listar = move |de: Option<PastaV>| {
        lendo.set(true);
        erro.set(String::new());
        let a = Args { drive_id: de.as_ref().map(|p| p.drive_id.clone()), id: de.map(|p| p.id) };
        spawn_local(async move {
            match chamar::<Vec<PastaV>>("nuvem_pastas", a).await {
                Ok(v) => lista.set(v),
                Err(e) => erro.set(e),
            }
            lendo.set(false);
        });
    };
    let abrir = move |_| {
        aberto.set(true);
        caminho.set(Vec::new());
        listar(None);
    };
    let entrar = move |p: PastaV| {
        caminho.update(|c| c.push(p.clone()));
        listar(Some(p));
    };
    let voltar = move |_| {
        caminho.update(|c| {
            c.pop();
        });
        listar(caminho.get_untracked().last().cloned());
    };
    let usar = move |_| {
        let c = caminho.get_untracked();
        if let Some(raiz) = c.first() {
            let resto = c.iter().skip(1).map(|p| p.nome.clone()).collect::<Vec<_>>().join("/");
            ao_escolher.run((raiz.nome.clone(), resto));
            aberto.set(false);
        }
    };
    view! {
        {move || (!aberto.get()).then(|| view! {
            <button class="botao primario" on:click=abrir>"Escolher a pasta da escola"</button>
        })}
        {move || aberto.get().then(|| view! {
            <div class="escolher-pasta">
                <p class="rotulo">{move || {
                    let c = caminho.get();
                    if c.is_empty() {
                        "Toque na pasta da escola (Compartilhados comigo):".to_owned()
                    } else {
                        format!("{} — toque na sua subpasta ou em \"Usar esta pasta\"", c.iter().map(|p| p.nome.clone()).collect::<Vec<_>>().join(" / "))
                    }
                }}</p>
                <div class="chips">
                    {move || (!caminho.get().is_empty()).then(|| view! {
                        <button class="botao primario" on:click=usar>"Usar esta pasta"</button>
                        <button class="chip" on:click=voltar>"← Voltar"</button>
                    })}
                    <button class="chip" on:click=move |_| aberto.set(false)>"Fechar"</button>
                </div>
                {move || lendo.get().then(|| view! { <p class="carregando">"Abrindo o OneDrive e lendo as pastas…"</p> })}
                <p class="erro">{move || erro.get()}</p>
                <div class="lista-pastas">
                    {move || lista.get().into_iter().map(|p| {
                        let nome = p.nome.clone();
                        view! { <button class="pasta" disabled=move || lendo.get() on:click=move |_| entrar(p.clone())>{format!("📁 {nome}")}</button> }
                    }).collect::<Vec<_>>()}
                    {move || (!lendo.get() && lista.get().is_empty() && erro.get().is_empty()).then(|| view! { <p class="meta">"Nenhuma subpasta aqui."</p> })}
                </div>
            </div>
        })}
    }
}

/// "qua, 18/11" a partir de AAAA-MM-DD.
fn dia_curto(data: &str) -> String {
    const NOMES: [&str; 7] = ["dom", "seg", "ter", "qua", "qui", "sex", "sáb"];
    let semana = ordoc_core::dia_da_semana(data).ok().map(|d| NOMES[usize::from(d) % 7]).unwrap_or("");
    format!("{semana}, {}/{}", data.get(8..10).unwrap_or_default(), data.get(5..7).unwrap_or_default())
}

/// As aulas de um dia (hoje é o primeiro): horário, turma, disciplina e escola, como a SED mostra.
fn aulas_do_dia(indice: usize, dia: ordoc_core::visao::AulasDoDiaVisao) -> impl IntoView {
    let titulo = format!("{} ({})", if indice == 0 { "Aulas de hoje" } else { "Próximo dia" }, dia_curto(&dia.data));
    let origem = if dia.aulas.is_empty() {
        "Nenhuma aula na SED para este dia (nem na mesma semana dos dias anteriores).".to_owned()
    } else if dia.referencia != dia.data {
        format!(
            "Pela grade de {}: a SED ainda não mostra este dia (confira se é feriado ou recesso).",
            dia_curto(&dia.referencia)
        )
    } else {
        String::new()
    };
    let linhas = dia
        .aulas
        .into_iter()
        .map(|a| {
            let cor = if a.cor == "grade" { String::new() } else { format!(" · {}", a.cor) };
            view! {
                <li>
                    <strong>{format!("{}–{}", a.inicio, a.fim)}</strong>
                    {format!(" {} · {} · {}{cor}", a.turma, a.disciplina, a.escola)}
                </li>
            }
        })
        .collect_view();
    view! {
        <p class="detalhe"><strong>{titulo}</strong></p>
        <ul class="aulas-do-dia">{linhas}</ul>
        <p class="meta">{origem}</p>
    }
}

/// Professor Presente: a cor de cada dia do mês (verde = frequência e registro próprios lançados).
#[component]
fn CartaoPresenca() -> impl IntoView {
    let (dados, set_dados) = signal::<Option<Result<VisaoPresenca, String>>>(None);
    let recarregar = move || {
        spawn_local(async move { set_dados.set(Some(chamar::<VisaoPresenca>("presenca", Nada {}).await)) });
    };
    recarregar();
    let fundo = expect_context::<tarefas::Tarefas>();
    let atualizando = fundo.rodando(&["atualizar_presenca"]);
    let (situacao, set_situacao) = signal(String::new());
    let atualizar = move |_| {
        set_situacao.set(tarefas::EM_FUNDO.to_owned());
        fundo.rodar::<String>("Professor Presente", "Lendo o calendário e as aulas do dia na SED…", Tela::Sed, "atualizar_presenca", String::clone, move |r| match r {
            Ok(m) => {
                set_situacao.set(m);
                recarregar();
            }
            Err(e) => set_situacao.set(e),
        });
    };
    let corpo = move || match dados.get() {
        Some(Ok(v)) => {
            let fora_do_verde: Vec<String> = v
                .dias
                .iter()
                .filter(|d| d.cor != "verde" && d.cor != "cinza")
                .map(|d| format!("{} {}", d.data.get(8..10).unwrap_or_default(), d.cor))
                .collect();
            let verdes = v.dias.iter().filter(|d| d.cor == "verde").count();
            let resumo = if fora_do_verde.is_empty() {
                format!("{verdes} dias verdes, nenhum dia com aula fora do verde")
            } else {
                format!("{verdes} verdes; fora do verde: {}", fora_do_verde.join(", "))
            };
            // P12 (24/11/2026): só hoje fica aberto; os próximos dias recolhidos (a tela SED pedia 4-5 rolagens até a
            // Avaliação e a Atribuição no A12)
            let mut dias = v.aulas.into_iter();
            let hoje = dias.next().map(|d| aulas_do_dia(0, d));
            let proximos: Vec<_> = dias.enumerate().map(|(i, d)| aulas_do_dia(i + 1, d)).collect();
            let n = proximos.len();
            let outros = (n > 0).then(|| view! {
                <details class="proximos-dias">
                    <summary>{format!("Próximos dias ({n})")}</summary>
                    {proximos}
                </details>
            });
            view! {
                {aviso_fonte(v.fonte)}
                {hoje}
                {outros}
                <p class="detalhe">{format!("Mês {}: {resumo}", v.mes)}</p>
            }
            .into_any()
        }
        Some(Err(e)) => view! { <p class="erro">{e}</p> }.into_any(),
        None => ().into_any(),
    };
    view! {
        <article class="item" id="cartao-presenca">
            <header>
                <h3>"Professor Presente"</h3>
                <button class="botao" on:click=atualizar disabled=move || atualizando.get()>
                    {move || if atualizando.get() { "Atualizando…" } else { "Atualizar o Professor Presente" }}
                </button>
            </header>
            {corpo}
            <p class="meta">{move || situacao.get()}</p>
            <p class="meta">"Dia amarelo ou branco: o Diário de Classe acerta o que ainda está no prazo; fora do prazo, a IA (\"minha aula ficou branca\") e o Fala.SP."</p>
        </article>
    }
}

/// "72,5%" ou "—".
fn pct(v: Option<f64>) -> String {
    v.map(|x| format!("{x:.1}%").replace('.', ",")).unwrap_or_else(|| "—".to_owned())
}

/// Avaliação de Desempenho (SED): o farol de cada escola e o que pesa nele (Diário de Classe, Formação, Metas,
/// Estudantes, Trio Gestor). Só leitura; nada do professor além dos números.
#[component]
fn CartaoAvaliacao() -> impl IntoView {
    use ordoc_core::visao::VisaoAvaliacao;
    let (dados, set_dados) = signal::<Option<Result<VisaoAvaliacao, String>>>(None);
    let recarregar = move || {
        spawn_local(async move { set_dados.set(Some(chamar::<VisaoAvaliacao>("avaliacao", Nada {}).await)) });
    };
    recarregar();
    let fundo = expect_context::<tarefas::Tarefas>();
    let atualizando = fundo.rodando(&["atualizar_avaliacao"]);
    let (situacao, set_situacao) = signal(String::new());
    let atualizar = move |_| {
        set_situacao.set(tarefas::EM_FUNDO.to_owned());
        fundo.rodar::<String>("Avaliação de Desempenho", "Lendo o farol na SED (uma escola por vez)…", Tela::Sed, "atualizar_avaliacao", String::clone, move |r| match r {
            Ok(m) => {
                set_situacao.set(m);
                recarregar();
            }
            Err(e) => set_situacao.set(e),
        });
    };
    let corpo = move || match dados.get() {
        Some(Ok(v)) => {
            let linhas = v
                .linhas
                .iter()
                .map(|l| {
                    let cor = l.farol.clone();
                    view! {
                        <li>
                            <span class=format!("login {cor}")>{match cor.as_str() { "?" => "farol: cor não lida".to_owned(), "cinza" => "farol sem cor na SED".to_owned(), c => format!("farol {c}") }}</span>
                            {format!(
                                " {} · Diário de Classe {} · Formação {} · Metas {} · Estudantes {} · Trio Gestor {}",
                                l.escola,
                                pct(l.diario_classe_pct),
                                pct(l.formacao_pct),
                                pct(l.metas_pct),
                                pct(l.estudantes_pct),
                                pct(l.trio_gestor_pct)
                            )}
                        </li>
                    }
                })
                .collect::<Vec<_>>();
            view! {
                {aviso_fonte(v.fonte.clone())}
                <ul>{linhas}</ul>
                <p class="meta">{format!("Lido em {}.", if v.atualizado.is_empty() { "—".to_owned() } else { v.atualizado.clone() })}</p>
            }
            .into_any()
        }
        Some(Err(e)) => view! { <p class="erro">{e}</p> }.into_any(),
        None => ().into_any(),
    };
    view! {
        <article class="item" id="cartao-avaliacao">
            <header>
                <h3>"Avaliação de Desempenho (farol)"</h3>
                <button class="botao" on:click=atualizar disabled=move || atualizando.get()>
                    {move || if atualizando.get() { "Lendo…" } else { "Atualizar a Avaliação" }}
                </button>
            </header>
            {corpo}
            <p class="meta">{move || situacao.get()}</p>
            <p class="meta">"Diário de Classe baixo: o Diário de Classe do Ordoc põe em dia o que ainda está no prazo; o que passou do prazo vai pelo Fala.SP (réplica pronta em Fala.SP)."</p>
        </article>
    }
}

// ---------------------------------------------------------------------------------------------
// Pedidos e respostas
// ---------------------------------------------------------------------------------------------

fn pedido_view(p: VisaoPedido) -> impl IntoView {
    let resposta = p.resposta.clone().map(|r| {
        view! {
            <blockquote>
                <span class="meta">{format!("Resposta de {}", p.respondido_em.clone().unwrap_or_default())}</span>
                <p>{r}</p>
            </blockquote>
        }
    });
    let resumo = match (&p.replica, &p.resposta) {
        (Some(r), _) => format!("Resposta recebida · réplica {} pronta", r.codigo),
        (None, Some(_)) => "Ver a resposta".to_owned(),
        (None, None) => String::new(),
    };
    let replica = match p.replica.clone() {
        None if p.resposta.is_some() && ponte::tem_tauri() => Some(
            view! { <p class="detalhe">"A regra não reconheceu esta resposta: leia e escolha a réplica."</p> }
                .into_any(),
        ),
        None => None,
        Some(r) => {
            let (texto, set_texto) = signal(r.modelo.clone().unwrap_or_default());
            let tem_modelo = r.modelo.is_some();
            // o que o Ordoc já sabe deste pedido entra pronto nos marcadores
            let modelo_base = r.modelo.clone().unwrap_or_default();
            let mut conhecidos = vec![("PROTOCOLO".to_owned(), p.protocolo.clone())];
            if let Some(d) = p.respondido_em.clone() {
                conhecidos.push(("DATA_RESPOSTA".to_owned(), d));
            }
            Some(
                view! {
                    <div class="replica">
                        <p><span class="selo destaque">{r.codigo.clone()}</span> " " {r.rotulo.clone()}</p>
                        <p class="detalhe">{r.orientacao.clone()}</p>
                        <Show when=move || tem_modelo>
                            <label class="rotulo">"Modelo (troque os [MARCADORES] antes de enviar):"</label>
                            <textarea
                                rows="7"
                                prop:value=move || texto.get()
                                on:input=move |ev| set_texto.set(event_target_value(&ev))
                            ></textarea>
                            <preencher::PreencherModelo modelo=modelo_base.clone() conhecidos=conhecidos.clone() set_texto=set_texto/>
                            <button class="botao" on:click=move |_| copiar(&texto.get_untracked())>
                                "Copiar texto"
                            </button>
                        </Show>
                        <details>
                            <summary>"Limites de toda réplica"</summary>
                            <p class="detalhe">{r.limites.clone()}</p>
                        </details>
                    </div>
                }
                .into_any(),
            )
        }
    };
    view! {
        <article class="item">
            <header>
                <h3>{p.assunto.clone()}</h3>
                <span class="selo">{p.situacao.clone()}</span>
            </header>
            <p class="meta mono">{format!("{} · {} · aberto em {}", p.canal, p.protocolo, p.aberto_em)}</p>
            // celular: resposta e réplica recolhidas (auditoria 19/11: a tela tinha 14 alturas de tela)
            {(resposta.is_some() || replica.is_some()).then(|| view! {
                <details>
                    <summary>{resumo}</summary>
                    {resposta}
                    {replica}
                </details>
            })}
        </article>
    }
}

#[component]
fn TelaPedidos() -> impl IntoView {
    let (dados, set_dados) = signal::<Option<Result<VisaoPedidos, String>>>(None);
    let recarregar = move || {
        spawn_local(async move { set_dados.set(Some(chamar::<VisaoPedidos>("pedidos", Nada {}).await)) });
    };
    recarregar();
    // "Atualizar": recarrega só a aba da Minha área do Fala.SP e lê a lista (só leitura).
    let fundo = expect_context::<tarefas::Tarefas>();
    let atualizando = fundo.rodando(&["atualizar_pedidos"]);
    let (situacao, set_situacao) = signal(String::new());
    let atualizar = move |_| {
        set_situacao.set(tarefas::EM_FUNDO.to_owned());
        fundo.rodar::<String>("Fala.SP", "Lendo a Minha área do Fala.SP (o painel é lento: até 1 minuto)…", Tela::Pedidos, "atualizar_pedidos", String::clone, move |r| match r {
            Ok(m) => {
                set_situacao.set(m);
                recarregar();
            }
            Err(e) => set_situacao.set(e),
        });
    };
    let conteudo = move || match dados.get() {
        None => view! { <p class="carregando">"Carregando…"</p> }.into_any(),
        Some(Err(e)) => view! { <p class="erro">{e}</p> }.into_any(),
        Some(Ok(v)) => {
            let lista = v.pedidos.into_iter().map(pedido_view).collect::<Vec<_>>();
            view! {
                {aviso_fonte(v.fonte)}
                <p class="explica">
                    "Cada resposta recebida (Fala SP ou e-mail) vem com o tipo (R1 a R7) e a réplica sugerida. "
                    "Você revisa, completa e envia pela janela do portal: o Ordoc não envia sozinho."
                </p>
                <div class="lista">{lista}</div>
            }
            .into_any()
        }
    };
    view! {
        <p class="meta">
            <button class="botao primario" on:click=atualizar disabled=move || atualizando.get()>
                {move || if atualizando.get() { "Atualizando…" } else { "Atualizar do Fala.SP" }}
            </button>
            " " {move || situacao.get()}
        </p>
        {conteudo}
    }
}

/// Caixa do Outlook (@professor): o que veio de órgão oficial, para não perder resposta de pedido.
#[component]
fn CaixaOutlook() -> impl IntoView {
    let (dados, set_dados) = signal::<Option<Result<VisaoCaixa, String>>>(None);
    let recarregar = move || {
        spawn_local(async move { set_dados.set(Some(chamar::<VisaoCaixa>("caixa", Nada {}).await)) });
    };
    recarregar();
    let fundo = expect_context::<tarefas::Tarefas>();
    let atualizando = fundo.rodando(&["atualizar_caixa"]);
    let (situacao, set_situacao) = signal(String::new());
    let atualizar = move |_| {
        set_situacao.set(tarefas::EM_FUNDO.to_owned());
        fundo.rodar::<String>("Caixa de e-mail", "Lendo a lista da caixa (sem abrir mensagem)…", Tela::Outlook, "atualizar_caixa", String::clone, move |r| match r {
            Ok(m) => {
                set_situacao.set(m);
                recarregar();
            }
            Err(e) => set_situacao.set(e),
        });
    };
    let corpo = move || match dados.get() {
        Some(Ok(v)) => {
            let oficiais = v
                .mensagens
                .iter()
                .filter(|m| m.oficial)
                .map(|m| {
                    let marca = if m.nao_lida { "● " } else { "" };
                    view! { <li>{format!("{marca}{} · {} · {}", m.data, m.dominio, m.assunto)}</li> }
                })
                .collect::<Vec<_>>();
            let nao_lidas = v.mensagens.iter().filter(|m| m.nao_lida).count();
            view! {
                {aviso_fonte(v.fonte)}
                <p class="detalhe">{format!("{} mensagens na lista, {nao_lidas} não lidas.", v.mensagens.len())}</p>
                {if oficiais.is_empty() {
                    view! { <p class="meta">"Nada de órgão oficial (*.sp.gov.br) na lista."</p> }.into_any()
                } else {
                    view! { <ul>{oficiais}</ul> }.into_any()
                }}
            }
            .into_any()
        }
        Some(Err(e)) => view! { <p class="erro">{e}</p> }.into_any(),
        None => ().into_any(),
    };
    view! {
        <article class="item">
            <header>
                <h3>"E-mail @professor (Outlook)"</h3>
                <button class="botao" on:click=atualizar disabled=move || atualizando.get()>
                    {move || if atualizando.get() { "Atualizando…" } else { "Atualizar do Outlook" }}
                </button>
            </header>
            {corpo}
            <p class="meta">{move || situacao.get()}</p>
            <p class="meta">"Só a lista visível: nada é aberto nem marcado como lido. Do remetente fica só o domínio."</p>
        </article>
    }
}

// ---------------------------------------------------------------------------------------------
// IA do Ordoc
// ---------------------------------------------------------------------------------------------

/// "Documento pronto na hora" (25/11/2026): a resposta da IA vira um Word (.docx). No celular abre o "Compartilhar"
/// do Android (Drive, OneDrive, WhatsApp ou salvar no aparelho); no PC vai para Documentos\Ordoc.
/// `canva` (fase 1 do Estúdio, 27/11/2026): mostra "Levar ao Canva", que leva o mesmo documento à tela Canva
/// Educação; lá o pedido é montado e higienizado no aparelho e o professor confere antes de abrir o Canva. Só onde o
/// documento não tem nome de aluno (IA e Central de documentos; o fechamento fica de fora).
#[component]
pub(crate) fn BotaoDocumento(titulo: String, texto: String, #[prop(optional)] canva: bool) -> impl IntoView {
    let (aviso, set_aviso) = signal(String::new());
    let ir = use_context::<WriteSignal<Tela>>();
    let pedido_canva = use_context::<canva::PedidoCanva>();
    // StoredValue deixa o fechamento Copy (dois botões usam o mesmo)
    let dados = StoredValue::new((titulo, texto));
    // Estúdio Ordoc (fase 2): o estilo começa no que o professor aprovou no "Ficou bom?"
    let estilo = RwSignal::new(EstiloDoc::default());
    let usado = StoredValue::new(EstiloDoc::default());
    let (avaliar, set_avaliar) = signal(false);
    spawn_local(async move {
        if let Ok(e) = chamar::<EstiloDoc>("estilo_ler", Nada {}).await {
            estilo.set(e);
        }
    });
    let salvar = move |formato: &'static str| {
        #[derive(Serialize)]
        struct Args {
            titulo: String,
            texto: String,
            formato: String,
            estilo: EstiloDoc,
        }
        let (titulo, texto) = dados.get_value();
        let e = estilo.get_untracked();
        let a = Args { titulo, texto, formato: formato.to_owned(), estilo: e.clone() };
        set_aviso.set("Montando o documento…".to_owned());
        set_avaliar.set(false);
        spawn_local(async move {
            match chamar::<String>("documento_salvar", a).await {
                Ok(m) => {
                    set_aviso.set(m);
                    // a planilha não tem estilo: só pergunta dos outros
                    if formato != "xlsx" {
                        usado.set_value(e);
                        set_avaliar.set(true);
                    }
                }
                Err(m) => set_aviso.set(m),
            }
        });
    };
    let responder = move |resposta: &'static str| {
        #[derive(Serialize)]
        struct Args {
            estilo: EstiloDoc,
            resposta: String,
        }
        let a = Args { estilo: usado.get_value(), resposta: resposta.to_owned() };
        set_avaliar.set(false);
        spawn_local(async move {
            match chamar::<String>("estilo_responder", a).await {
                Ok(m) | Err(m) => set_aviso.set(m),
            }
            if let Ok(novo) = chamar::<EstiloDoc>("estilo_ler", Nada {}).await {
                // o modelo (folha, cartões, placas) fica o que está escolhido
                estilo.update(|e| {
                    e.tema = novo.tema;
                    e.letra_maior = novo.letra_maior;
                });
            }
        });
    };
    let chip_tema = move |valor: &'static str, rotulo: &'static str| {
        view! {
            <button class="chip" class:sel=move || estilo.get().tema == valor
                aria-pressed=move || (estilo.get().tema == valor).to_string()
                on:click=move |_| estilo.update(|e| e.tema = valor.to_owned())>{rotulo}</button>
        }
    };
    let chip_modelo = move |valor: &'static str, rotulo: &'static str| {
        view! {
            <button class="chip" class:sel=move || estilo.get().modelo == valor
                aria-pressed=move || (estilo.get().modelo == valor).to_string()
                on:click=move |_| estilo.update(|e| e.modelo = valor.to_owned())>{rotulo}</button>
        }
    };
    view! {
        <button class="botao primario grande" on:click=move |_| salvar("docx")>"Salvar ou enviar em Word"</button>
        " "
        <button class="botao grande" on:click=move |_| salvar("xlsx")>"Em planilha (Excel)"</button>
        " "
        <button class="botao grande" on:click=move |_| salvar("pdf")>"Em PDF"</button>
        " "
        <button class="botao grande" on:click=move |_| salvar("pptx")>"Em slides (PowerPoint)"</button>
        {(canva && ir.is_some() && pedido_canva.is_some()).then(|| view! {
            " "
            <button class="botao grande canva" on:click=move |_| {
                let (titulo, texto) = dados.get_value();
                if let (Some(ir), Some(p)) = (ir, pedido_canva) {
                    // fase 3 do Estúdio: título + texto e o estilo escolhido viram o roteiro para a IA do Canva
                    p.0.set(format!("{}\n{}", titulo.trim(), texto.trim()));
                    p.1.set(Some(estilo.get_untracked()));
                    ir.set(Tela::Canva);
                }
            }><span aria-hidden="true">"🎨"</span>" Levar ao Canva"</button>
        })}
        // fase 4 do Estúdio: as figuras exatas do documento vão direto para os Uploads da conta do Canva
        {dados.get_value().1.to_lowercase().contains("[figura:").then(|| view! {
            " "
            <button class="botao grande" on:click=move |_| {
                #[derive(Serialize)]
                struct Args {
                    texto: String,
                }
                let a = Args { texto: dados.get_value().1 };
                set_aviso.set("Enviando as figuras exatas para os seus Uploads do Canva…".to_owned());
                spawn_local(async move {
                    match chamar::<String>("canva_enviar_figuras", a).await {
                        Ok(m) => set_aviso.set(m),
                        Err(m) => set_aviso.set(format!(
                            "{m}. (A conta do Canva se conecta em Alunos e Docs > Canva Educação > Minha conta do Canva.)"
                        )),
                    }
                });
            }><span aria-hidden="true">"🖼"</span>" Enviar figuras ao Canva"</button>
        })}
        <p class="meta">{move || aviso.get()}</p>
        {move || avaliar.get().then(|| {
            let maior = usado.get_value().letra_maior;
            view! {
                <div class="ficou-bom" role="group" aria-label="Ficou bom?">
                    <strong>"Ficou bom?"</strong>
                    <button class="chip" on:click=move |_| responder("bom")>
                        <span aria-hidden="true">"👍"</span>" Ficou bom"</button>
                    <button class="chip" on:click=move |_| responder(if maior { "letra_menor" } else { "letra_maior" })>
                        {if maior { "Letra menor" } else { "Letra maior" }}</button>
                    <button class="chip" on:click=move |_| responder("menos_cor")>"Menos cor"</button>
                    <button class="chip" on:click=move |_| responder("mais_cor")>"Mais cor"</button>
                </div>
            }
        })}
        // abaixo dos botões: o PDF comum fica onde estava (A12: acima, custava +1 rolagem)
        <details class="estudio">
            <summary><span aria-hidden="true">"🖌"</span>" Estilo: "{move || estilo.get().resumo()}</summary>
            <div class="estudio-linha" role="group" aria-label="Modelo do PDF">
                <span class="meta">"Modelo do PDF:"</span>
                {chip_modelo("folha", "Folha")}
                {chip_modelo("cartoes", "Cartões 2×2 (recortar)")}
                {chip_modelo("placas", "Placas (1 por página)")}
                {chip_modelo("selo", "Selo (2 por folha)")}
            </div>
            <div class="estudio-linha" role="group" aria-label="Cores">
                <span class="meta">"Cores:"</span>
                {chip_tema("ordoc", "Ordoc")}
                {chip_tema("gincana", "Gincana (coloridas)")}
                {chip_tema("pb", "Preto e branco (xerox)")}
                <button class="chip" class:sel=move || estilo.get().letra_maior
                    aria-pressed=move || estilo.get().letra_maior.to_string()
                    on:click=move |_| estilo.update(|e| e.letra_maior = !e.letra_maior)>"Letra maior"</button>
            </div>
        </details>
    }
}

/// Estilo do documento (igual ao `estudio::Estilo` do app): cores `ordoc`/`gincana`/`pb`, modelo do PDF
/// `folha`/`cartoes`/`placas` e letra maior.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct EstiloDoc {
    tema: String,
    modelo: String,
    letra_maior: bool,
}

impl Default for EstiloDoc {
    fn default() -> Self {
        Self { tema: "ordoc".into(), modelo: "folha".into(), letra_maior: false }
    }
}

impl EstiloDoc {
    fn resumo(&self) -> String {
        let modelo = match self.modelo.as_str() {
            "cartoes" => "cartões 2×2",
            "placas" => "placas",
            "selo" => "selo",
            _ => "folha",
        };
        let cores = match self.tema.as_str() {
            "gincana" => "cores da gincana",
            "pb" => "preto e branco",
            _ => "cores do Ordoc",
        };
        let letra = if self.letra_maior { " · letra maior" } else { "" };
        format!("{modelo} · {cores}{letra}")
    }
}


/// "Minha rotina" (pedido de 25/11/2026: memória adaptada à rotina escolar): o professor escreve uma vez as turmas,
/// matérias, escolas e plataformas, e a IA usa em toda pergunta. Sem nome de aluno.
#[component]
fn MinhaRotina() -> impl IntoView {
    let (texto, set_texto) = signal(String::new());
    let (aviso, set_aviso) = signal(String::new());
    spawn_local(async move {
        if let Ok(t) = chamar::<String>("rotina_ler", Nada {}).await {
            set_texto.set(t);
        }
    });
    let guardar = move |_| {
        #[derive(Serialize)]
        struct Args {
            texto: String,
        }
        let t = texto.get_untracked();
        spawn_local(async move {
            match chamar::<String>("rotina_gravar", Args { texto: t }).await {
                Ok(m) | Err(m) => set_aviso.set(m),
            }
        });
    };
    view! {
        <details class="topico">
            <summary><span class="topico-nome">"Minha rotina (memória da IA)"</span>
                <span class="meta">{move || if texto.get().trim().is_empty() { "ainda vazia" } else { "a IA já usa" }}</span></summary>
            <p class="meta">"Escreva suas turmas, matérias, escolas e plataformas. A IA usa em toda pergunta e não "
                "pergunta de novo. Nunca escreva nome de aluno aqui."</p>
            <textarea rows="4" maxlength="800"
                placeholder="Ex.: EE da manhã: 2ª A e 2ª C (Redes, Back-End, Front-End) na Educação Profissional; 3ª B (Banco de Dados). Tarefa SP e Sala do Futuro toda semana."
                prop:value=move || texto.get()
                on:input=move |ev| set_texto.set(event_target_value(&ev))></textarea>
            <button class="botao primario" on:click=guardar>"Guardar a rotina"</button>
            <p class="meta">{move || aviso.get()}</p>
        </details>
    }
}

/// Uma conversa do histórico da IA (`conversas.rs` no app; só no aparelho, cifrada).
#[derive(Clone, Debug, serde::Deserialize)]
struct ConversaV {
    quando: String,
    pergunta: String,
    resposta: String,
    motor: String,
}

/// Menu **Conversas** (fase 1 do Estúdio Ordoc, 27/11/2026; antes era a sanfona "Conversas anteriores" no fim da
/// tela): no PC fica fixo ao lado do chat; no celular abre pelo botão "☰ Conversas" (o Voltar do Android fecha, pelo
/// `aria-expanded`). Tocar numa conversa abre a pergunta e a resposta no chat, com Word/PDF/slides e Levar ao Canva.
/// Só deste aparelho, cifradas (`conversas.rs`).
#[component]
fn ConversasIa(versao: ReadSignal<u32>, aberta: RwSignal<Option<ConversaV>>, nova: Callback<()>) -> impl IntoView {
    let (lista, set_lista) = signal::<Option<Result<Vec<ConversaV>, String>>>(None);
    let (aviso, set_aviso) = signal(String::new());
    let (gaveta, set_gaveta) = signal(false);
    Effect::new(move |_| {
        versao.track();
        spawn_local(async move { set_lista.set(Some(chamar::<Vec<ConversaV>>("conversas_listar", Nada {}).await)) });
    });
    let (confirmar, set_confirmar) = signal(false);
    let apagar = move |_| {
        if !confirmar.get_untracked() {
            set_confirmar.set(true);
            return;
        }
        set_confirmar.set(false);
        spawn_local(async move {
            match chamar::<()>("conversas_apagar", Nada {}).await {
                Ok(()) => {
                    set_aviso.set("Conversas apagadas deste aparelho.".to_owned());
                    set_lista.set(Some(Ok(Vec::new())));
                    aberta.set(None);
                }
                Err(e) => set_aviso.set(e),
            }
        });
    };
    let quantas = move || match lista.get() {
        Some(Ok(v)) if !v.is_empty() => format!(" ({})", v.len()),
        _ => String::new(),
    };
    view! {
        <button class="botao conversas-abrir" aria-controls="conversas-lista"
            aria-expanded=move || gaveta.get().to_string()
            on:click=move |_| set_gaveta.update(|g| *g = !*g)>
            <span aria-hidden="true">"☰"</span>" Conversas" {quantas}
        </button>
        <aside id="conversas-lista" class="conversas" class:aberta=move || gaveta.get() aria-label="Conversas com a IA">
            <button class="botao primario" on:click=move |_| {
                nova.run(());
                set_gaveta.set(false);
            }>"＋ Nova conversa"</button>
            <p class="meta">"Só neste aparelho, cifradas."</p>
            {move || match lista.get() {
                None => view! { <p class="carregando">"Carregando…"</p> }.into_any(),
                Some(Err(e)) => view! { <p class="erro">{e}</p> }.into_any(),
                Some(Ok(v)) if v.is_empty() => view! { <p class="meta">"Nenhuma conversa ainda."</p> }.into_any(),
                Some(Ok(v)) => v
                    .into_iter()
                    .map(|c| {
                        let resumo: String = c.pergunta.chars().take(70).collect();
                        let meta = c.quando.clone();
                        let (q, p) = (c.quando.clone(), c.pergunta.clone());
                        let atual =
                            move || aberta.with(|a| a.as_ref().is_some_and(|x| x.quando == q && x.pergunta == p));
                        view! {
                            <button class="conversa-item" class:atual=atual on:click=move |_| {
                                aberta.set(Some(c.clone()));
                                set_gaveta.set(false);
                                set_timeout(|| ir_para("conversa-aberta"), std::time::Duration::from_millis(60));
                            }>
                                <strong>{resumo}</strong>
                                <span class="meta">{meta}</span>
                            </button>
                        }
                    })
                    .collect::<Vec<_>>()
                    .into_any(),
            }}
            <button class="botao" on:click=apagar>
                {move || if confirmar.get() { "Toque de novo para apagar TODAS (não tem volta)" } else { "Apagar as conversas" }}
            </button>
            <p class="meta" role="status">{move || aviso.get()}</p>
        </aside>
    }
}

#[component]
fn TelaIa(ir_para: WriteSignal<Tela>) -> impl IntoView {
    let (texto, set_texto) = signal(String::new());
    let (resposta, set_resposta) = signal::<Option<Result<VisaoEntender, String>>>(None);
    let perguntar = move || {
        #[derive(Serialize)]
        struct Args {
            texto: String,
        }
        let t = texto.get_untracked();
        set_resposta.set(None);
        spawn_local(async move { set_resposta.set(Some(chamar("entender", Args { texto: t }).await)) });
    };
    // pedido escrito na barra de cima (redesign de 26/11/2026): a IA diz o que entendeu assim que a tela abre
    if let Some(p) = use_context::<pilares::PedidoIa>() {
        let t = p.0.get_untracked();
        if !t.is_empty() {
            p.0.set(String::new());
            set_texto.set(t);
            perguntar();
        }
    }
    let pedido_canva = use_context::<canva::PedidoCanva>();
    let (versao_hist, set_versao_hist) = signal(0u32);
    let aberta = RwSignal::new(None::<ConversaV>);
    // Dúvida respondida pela IA (online se houver; senão o modelo local).
    let (duvida, set_duvida) = signal::<Option<Result<VisaoDuvida, String>>>(None);
    let (pensando, set_pensando) = signal(false);
    let estado_ia = carregar::<VisaoEstadoIa>("estado_ia");
    let (aviso_ia, set_aviso_ia) = signal(String::new());
    let responder = move || {
        #[derive(Serialize)]
        struct Args {
            texto: String,
        }
        let t = texto.get_untracked();
        set_duvida.set(None);
        aberta.set(None);
        set_pensando.set(true);
        spawn_local(async move {
            set_duvida.set(Some(chamar("perguntar", Args { texto: t }).await));
            set_pensando.set(false);
            set_versao_hist.update(|v| *v += 1);
        });
    };
    // Falar (25/11/2026): a fala vira texto na caixa e a IA diz o que entendeu ANTES de qualquer coisa; se não
    // entendeu, mostra as opções e pergunta (nunca adivinha nem age só pelo áudio).
    let (ouvindo, set_ouvindo) = signal(String::new());
    let falar = move |_| {
        set_ouvindo.set("Ouvindo… fale com calma o que precisa (ex.: \"preciso lançar a chamada de ontem\").".to_owned());
        spawn_local(async move {
            match chamar::<String>("ouvir_voz", Nada {}).await {
                Ok(t) if t.trim().is_empty() => set_ouvindo.set("Não ouvi nada. Toque em Falar e tente de novo.".to_owned()),
                Ok(t) => {
                    set_ouvindo.set(format!("Você disse: \"{}\". Confira abaixo se entendi certo.", t.trim()));
                    set_texto.set(t.trim().to_owned());
                    perguntar();
                }
                Err(e) => set_ouvindo.set(e),
            }
        });
    };
    let ligar_local = move |_| {
        spawn_local(async move {
            match chamar::<String>("ligar_ia_local", Nada {}).await {
                Ok(m) | Err(m) => set_aviso_ia.set(m),
            }
        });
    };
    let escolher = move |intencao: String| {
        #[derive(Serialize)]
        struct Args {
            intencao: String,
        }
        spawn_local(async move { set_resposta.set(Some(chamar("escolher", Args { intencao }).await)) });
    };
    // Ponte com o Univo: pedidos recebidos (nunca executam sozinhos) e pareamento do pipe.
    let (ponte, set_ponte) = signal::<Option<Result<VisaoPonte, String>>>(None);
    let recarregar_ponte = move || {
        spawn_local(async move { set_ponte.set(Some(chamar::<VisaoPonte>("estado_ponte", Nada {}).await)) });
    };
    recarregar_ponte();
    let (codigo, set_codigo) = signal(String::new());
    let parear = move |_| {
        spawn_local(async move {
            match chamar::<String>("parear_ponte", Nada {}).await {
                Ok(c) => set_codigo.set(format!("Código para digitar no Univo: {c} (vale 2 minutos, 3 tentativas)")),
                Err(e) => set_codigo.set(e),
            }
        });
    };
    let dispensar = move |id: String| {
        #[derive(Serialize)]
        struct Args {
            id: String,
        }
        spawn_local(async move {
            let _ = chamar::<()>("dispensar_pedido_ponte", Args { id }).await;
            recarregar_ponte();
        });
    };
    let pedidos_ponte = move || match ponte.get() {
        Some(Ok(p)) if !p.pedidos.is_empty() => p
            .pedidos
            .into_iter()
            .map(|x| {
                let (intencao, id) = (x.intencao.clone(), x.id.clone());
                let params = x
                    .parametros
                    .iter()
                    .map(|(k, v)| view! { <li class="mono">{format!("{k}: {v}")}</li> })
                    .collect::<Vec<_>>();
                view! {
                    <article class="item">
                        <header>
                            <h3>{if x.descricao.is_empty() { format!("Pedido de {}: {}", x.origem, x.intencao) } else { format!("{} pede: {}", x.origem, x.descricao) }}</h3>
                            <span class="selo mono">{x.id.clone()}</span>
                        </header>
                        <ul>{params}</ul>
                        <p class="meta">"Nada roda sem o seu toque; cada escrita no portal ainda pede o seu \"sim\"."</p>
                        <button class="botao primario" on:click=move |_| escolher(intencao.clone())>"Revisar"</button>
                        <button class="botao" on:click=move |_| dispensar(id.clone())>"Dispensar"</button>
                    </article>
                }
            })
            .collect::<Vec<_>>()
            .into_any(),
        Some(Ok(_)) => view! { <p class="meta">"Nenhum pedido esperando."</p> }.into_any(),
        _ => ().into_any(),
    };
    let nova = Callback::new(move |_: ()| {
        set_texto.set(String::new());
        set_resposta.set(None);
        set_duvida.set(None);
        aberta.set(None);
    });
    let exemplos = [
        "minha aula ficou branca",
        "o que falta para eu ficar 100%",
        "responde o indeferimento do protocolo",
        "quais semanas da efape faltam",
        "entrar na reunião do multiplica",
    ];
    view! {
      <div class="ia-layout">
        <ConversasIa versao=versao_hist aberta=aberta nova=nova/>
        <div class="ia-principal">
        // conversa aberta pelo menu: em cima, para aparecer sem rolar (A12: eram 5 rolagens até os botões)
        {move || aberta.get().map(|c| {
            let p = c.pergunta.clone();
            view! {
                <article id="conversa-aberta" class="item entendi conversa-aberta">
                    <header>
                        <h3>{c.pergunta.clone()}</h3>
                        <span class="selo mono">{format!("{} · {}", c.quando, c.motor)}</span>
                    </header>
                    <p class="resposta-ia">{c.resposta.clone()}</p>
                    <BotaoDocumento titulo=c.pergunta.clone() texto=c.resposta.clone() canva=true/>
                    <button class="chip" on:click=move |_| {
                        set_texto.set(p.clone());
                        aberta.set(None);
                    }>"Perguntar de novo"</button>
                </article>
            }
        })}
        // linguagem simples (v2, fase 8): a lista técnica dos motores fica só no title (e no Modo técnico)
        <p class="meta" title=move || estado_ia.get().and_then(Result::ok)
            .map(|s| s.motores.iter().map(|(id, a)| format!("{id}: {a}")).collect::<Vec<_>>().join(", ")).unwrap_or_default()>
            {move || match estado_ia.get() {
                None => "Assistente: verificando…".to_owned(),
                Some(Err(e)) => format!("Assistente: {e}"),
                Some(Ok(s)) => format!(
                    "Assistente: {}",
                    match s.estado.as_str() {
                        "online" => "com internet, respostas mais rápidas",
                        "local" => "sem internet, no próprio aparelho (texto mais simples)",
                        _ => "desligado agora. Entender pedidos e levar à tela certa funciona; tirar dúvidas por texto volta quando ele estiver ligado",
                    }
                ),
            }}
            <Show when=move || estado_ia.get().and_then(Result::ok).is_some_and(|s| s.pode_ligar_local && s.estado != "local")>
                " " <button class="chip" on:click=ligar_local>"Ligar o assistente sem internet"</button>
            </Show>
            " " {move || aviso_ia.get()}
        </p>
        <Show when=move || estado_ia.get().and_then(Result::ok).is_some_and(|s| s.estado == "online" && s.nomes_protegidos == 0)>
            <p class="fonte exemplo">
                "Nenhum nome protegido: CPF, e-mail e RA saem trocados por marcadores, mas nome de aluno não. "
                "Não escreva nomes na pergunta, ou ponha a lista (um por linha) em "
                <span class="mono">{move || estado_ia.get().and_then(Result::ok).map(|s| s.arquivo_nomes).unwrap_or_default()}</span>
                " e reabra o app."
            </p>
        </Show>
        <p class="explica">
            "Escreva o que precisa. A IA do Ordoc entende aqui no aparelho (igual com ou sem internet), "
            "diz o que entendeu e leva à tela que resolve. Toda escrita em portal pede o seu \"sim\"."
        </p>
        <div class="pergunta">
            <textarea
                rows="3"
                placeholder="Ex.: minha aula de ontem ficou branca no Professor Presente"
                prop:value=move || texto.get()
                on:input=move |ev| set_texto.set(event_target_value(&ev))
            ></textarea>
            <div>
                <button class="botao primario grande" on:click=falar>"🎤 Falar"</button>
                <button class="botao primario" on:click=move |_| perguntar()>"Entender"</button>
                <button class="botao" on:click=move |_| responder()>"Perguntar à IA"</button>
            </div>
        </div>
        <p class="meta grande">{move || ouvindo.get()}</p>
        {move || pensando.get().then(|| view! { <p class="carregando">"A IA está respondendo…"</p> })}
        {move || match duvida.get() {
            None => ().into_any(),
            Some(Err(e)) => view! { <p class="erro">{e}</p> }.into_any(),
            Some(Ok(d)) => {
                let selo = if d.online { "online" } else { "offline" };
                let aviso = d.modo_offline.then(|| view! { <p class="meta">"Modo offline: texto mais simples."</p> });
                view! {
                    <article class="item entendi">
                        <header>
                            <h3>"Resposta da IA do Ordoc"</h3>
                            <span class="selo mono">{format!("{} · {}", selo, d.motor)}</span>
                        </header>
                        <p class="resposta-ia">{d.texto.clone()}</p>
                        {aviso}
                        <BotaoDocumento titulo=texto.get_untracked() texto=d.texto.clone() canva=true/>
                        <p class="meta">"É consulta, não decisão: confira norma, prazo e número na fonte antes de usar."</p>
                    </article>
                }
                .into_any()
            }
        }}
        <MinhaRotina/>
        <div class="chips">
            {exemplos
                .into_iter()
                .map(|e| {
                    view! {
                        <button class="chip" on:click=move |_| set_texto.set(e.to_owned())>{e}</button>
                    }
                })
                .collect::<Vec<_>>()}
        </div>
        <h2>"Pedidos do Univo"</h2>
        <p class="meta">
            {move || match ponte.get() {
                None => "Univo: verificando a ligação…".to_owned(),
                Some(Err(e)) => format!("Univo: {e}"),
                Some(Ok(p)) => format!("Univo: {}", pilares::univo_em_palavras(&p.situacao).0),
            }}
            <Show when=move || ponte.get().and_then(Result::ok).is_some_and(|p| pilares::univo_em_palavras(&p.situacao).1)>
                " " <button class="chip" on:click=parear>"Parear com o Univo"</button>
            </Show>
            " " <button class="chip" on:click=move |_| recarregar_ponte()>"Ver de novo"</button>
            " " <span class="mono">{move || codigo.get()}</span>
        </p>
        <div class="lista">{pedidos_ponte}</div>
        {move || match resposta.get() {
            None => ().into_any(),
            Some(Err(e)) => view! { <p class="erro">{e}</p> }.into_any(),
            Some(Ok(r)) if r.intencao.is_some() => {
                let tela = r.tela.as_deref().and_then(Tela::do_id);
                let params = r
                    .parametros
                    .iter()
                    .map(|(k, v)| view! { <li class="mono">{format!("{k}: {v}")}</li> })
                    .collect::<Vec<_>>();
                view! {
                    <article class="item entendi">
                        <h3>"Entendi: " {r.descricao.clone()} ". Certo?"</h3>
                        <p class="meta">{format!("decidido {}", r.como)}</p>
                        <ul>{params}</ul>
                        <p class="acao">{r.proximo_passo.clone()}</p>
                        {tela
                            .map(|t| {
                                view! {
                                    <button class="botao primario" on:click=move |_| {
                                        // design no Canva: o pedido escrito vai junto para a tela do Canva
                                        if t == Tela::Canva {
                                            if let Some(pc) = pedido_canva {
                                                pc.0.set(texto.get_untracked());
                                                pc.1.set(None);
                                            }
                                        }
                                        ir_para.set(t)
                                    }>
                                        "Sim, abrir"
                                    </button>
                                }
                            })}
                        <button class="botao" on:click=move |_| set_resposta.set(None)>"Não, vou reescrever"</button>
                    </article>
                }
                .into_any()
            }
            Some(Ok(r)) => {
                let opcoes = r
                    .candidatos
                    .into_iter()
                    .map(|(id, desc)| {
                        view! {
                            <button class="chip" on:click=move |_| escolher(id.clone())>{desc}</button>
                        }
                    })
                    .collect::<Vec<_>>();
                view! {
                    <article class="item">
                        <p>{r.proximo_passo.clone()}</p>
                        <div class="chips">{opcoes}</div>
                    </article>
                }
                .into_any()
            }
        }}
        </div>
      </div>
    }
}

// ---------------------------------------------------------------------------------------------
// EFAPE e Multiplica
// ---------------------------------------------------------------------------------------------

fn semana_view(s: SemanaVisao, aviso: WriteSignal<String>) -> impl IntoView {
    let pct = s.percentual.clamp(0.0, 100.0);
    let completa = pct >= 100.0 && s.faltam.is_empty();
    let faltam = s.faltam.iter().map(|f| view! { <li>{f.clone()}</li> }).collect::<Vec<_>>();
    let link = s.link.clone();
    view! {
        <article class="item" class:completa=completa>
            <header>
                <h3>{s.nome.clone()}</h3>
                <span class=format!("selo mono {}", cor_regua(pct))>{crate::pecas::pct_com_icone(pct)}</span>
            </header>
            <div class=format!("barra {}", cor_regua(pct))><div class="barra-cheia" style=format!("width:{pct:.1}%")></div></div>
            <ul>{faltam}</ul>
            {link
                .map(|u| {
                    view! {
                        <button
                            class="botao"
                            on:click=move |_| abrir_portal("AvaEfape", Some(u.clone()), aviso)
                        >
                            "Abrir no AVA (o vídeo tem o botão Flutuar)"
                        </button>
                    }
                })}
        </article>
    }
}

fn encontro_view(e: EncontroVisao, hoje: String, aviso: WriteSignal<String>) -> impl IntoView {
    let abre = e.pesquisa_abre.clone().unwrap_or_default();
    let fecha = e.pesquisa_fecha.clone().unwrap_or_default();
    let lida = e.situacao.clone().unwrap_or_default().to_uppercase();
    let (situacao, classe, aberta) = if lida.contains("RESPOND") {
        ("pesquisa respondida (lida na SED)".to_owned(), "item completa", false)
    } else if lida.contains("ENCERR") {
        ("pesquisa ENCERRADA sem resposta (lida na SED): ver Solicitação de Recurso".to_owned(), "item vencido", false)
    } else if !lida.is_empty() {
        (format!("pesquisa: {lida}"), "item vencendo", true)
    } else if e.pesquisa_feita {
        ("pesquisa feita".to_owned(), "item completa", false)
    } else if !abre.is_empty() && hoje < abre {
        (format!("pesquisa abre em {abre}"), "item", false)
    } else if !fecha.is_empty() && hoje > fecha {
        (format!("pesquisa fechou em {fecha} sem resposta"), "item vencido", false)
    } else {
        (format!("PESQUISA ABERTA até {fecha}"), "item vencendo", true)
    };
    let link = e.link.clone();
    view! {
        <article class=classe>
            <header>
                <h3>{e.titulo.clone()}</h3>
                <span class="selo mono">{e.data.clone()}</span>
            </header>
            <p class="acao">{situacao}</p>
            {link
                .map(|u| {
                    view! {
                        <button class="botao" on:click=move |_| abrir_portal("TeamsWeb", Some(u.clone()), aviso)>
                            "Entrar no encontro (Teams web, conta @professor)"
                        </button>
                    }
                })}
            <Show when=move || aberta>
                <button
                    class="botao primario"
                    on:click=move |_| {
                        abrir_portal(
                            "Sed",
                            Some("https://sed.educacao.sp.gov.br/".into()),
                            aviso,
                        )
                    }
                >
                    "Fazer a pesquisa na SED"
                </button>
            </Show>
        </article>
    }
}

#[component]
fn TelaEfape() -> impl IntoView {
    let (dados, set_dados) = signal::<Option<Result<VisaoEfape, String>>>(None);
    let recarregar = move || {
        spawn_local(async move { set_dados.set(Some(chamar::<VisaoEfape>("efape", Nada {}).await)) });
    };
    recarregar();
    let (aviso, set_aviso) = signal(String::new());
    // "Atualizar": lê o AVA na aba já logada do navegador do Ordoc e grava o efape.json (só leitura).
    let fundo = expect_context::<tarefas::Tarefas>();
    let atualizando = fundo.rodando(&["atualizar_efape", "atualizar_multiplica"]);
    let (situacao, set_situacao) = signal(String::new());
    let atualizar = move |_| {
        set_situacao.set(tarefas::EM_FUNDO.to_owned());
        fundo.rodar::<String>("AVA-EFAPE", "Lendo o AVA-EFAPE…", Tela::Efape, "atualizar_efape", String::clone, move |r| match r {
            Ok(m) => {
                set_situacao.set(m);
                recarregar();
            }
            Err(e) => set_situacao.set(e),
        });
    };
    let atualizar_multiplica = move |_| {
        set_situacao.set(tarefas::EM_FUNDO.to_owned());
        fundo.rodar::<String>("Multiplica", "Lendo as pesquisas do Multiplica na SED…", Tela::Efape, "atualizar_multiplica", String::clone, move |r| match r {
            Ok(m) => {
                set_situacao.set(m);
                recarregar();
            }
            Err(e) => set_situacao.set(e),
        });
    };
    let hoje = ponte::hoje();
    let conteudo = move || {
        let hoje = hoje.clone();
        match dados.get() {
            None => view! { <p class="carregando">"Carregando…"</p> }.into_any(),
            Some(Err(e)) => view! { <p class="erro">{e}</p> }.into_any(),
            Some(Ok(v)) => {
                let faltando = v.semanas.iter().filter(|s| s.percentual < 100.0 || !s.faltam.is_empty()).count();
                // celular: só as semanas por terminar à vista; as concluídas recolhidas (auditoria 19/11)
                let (por_fazer, feitas): (Vec<_>, Vec<_>) =
                    v.semanas.into_iter().partition(|s| s.percentual < 100.0 || !s.faltam.is_empty());
                let n_feitas = feitas.len();
                let semanas = por_fazer.into_iter().map(|s| semana_view(s, set_aviso)).collect::<Vec<_>>();
                let concluidas = feitas.into_iter().map(|s| semana_view(s, set_aviso)).collect::<Vec<_>>();
                let encontros = v
                    .encontros
                    .into_iter()
                    .map(|e| encontro_view(e, hoje.clone(), set_aviso))
                    .collect::<Vec<_>>();
                let links = v
                    .links
                    .into_iter()
                    .map(|(nome, url)| {
                        let portal = if url.contains("avaefape") { "AvaEfape" } else { "Sed" };
                        view! {
                            <button class="chip" on:click=move |_| abrir_portal(portal, Some(url.clone()), set_aviso)>
                                {nome}
                            </button>
                        }
                    })
                    .collect::<Vec<_>>();
                view! {
                    {aviso_fonte(v.fonte)}
                    <p class="erro">{move || aviso.get()}</p>
                    <h2>{format!("Semanas da formação · {faltando} por terminar")}</h2>
                    <details>
                        <summary>"Como funciona"</summary>
                        <p class="explica">
                            "O % é o da página do curso (o painel do AVA fica em cache). Regra da jornada: 100% "
                            "das interações e 98% de cada vídeo. O botão Flutuar põe o MESMO vídeo numa janela por "
                            "cima: o AVA continua contando."
                        </p>
                    </details>
                    <div class="lista grade-cards">{semanas}</div>
                    {(n_feitas > 0).then(|| view! {
                        <details>
                            <summary>{format!("Semanas concluídas ({n_feitas})")}</summary>
                            <div class="lista grade-cards">{concluidas}</div>
                        </details>
                    })}
                    <h2>"Multiplica SP"</h2>
                    <p class="meta">
                        <button class="botao" on:click=atualizar_multiplica disabled=move || atualizando.get()>
                            "Atualizar do Multiplica"
                        </button>
                        " (abra antes, na SED, a página da Pesquisa do Multiplica)"
                    </p>
                    <p class="explica">
                        "A pesquisa da SED abre no dia seguinte ao encontro e fecha um dia antes do próximo."
                    </p>
                    <div class="lista">{encontros}</div>
                    <div class="chips">{links}</div>
                }
                .into_any()
            }
        }
    };
    view! {
        <p class="meta">
            <button class="botao primario" on:click=atualizar disabled=move || atualizando.get()>
                {move || if atualizando.get() { "Atualizando…" } else { "Atualizar da EFAPE" }}
            </button>
            " " {move || situacao.get()}
        </p>
        {conteudo}
    }
}

// ---------------------------------------------------------------------------------------------
// Plataforma EP
// ---------------------------------------------------------------------------------------------

#[component]
fn TelaEp() -> impl IntoView {
    let (dados, set_dados) = signal::<Option<Result<VisaoEp, String>>>(None);
    let recarregar = move || {
        spawn_local(async move { set_dados.set(Some(chamar::<VisaoEp>("ep", Nada {}).await)) });
    };
    recarregar();
    let (aviso, set_aviso) = signal(String::new());
    let fundo = expect_context::<tarefas::Tarefas>();
    let atualizando = fundo.rodando(&["atualizar_ep", "atualizar_tarefasp"]);
    let (situacao, set_situacao) = signal(String::new());
    let atualizar = move |_| {
        set_situacao.set(tarefas::EM_FUNDO.to_owned());
        fundo.rodar::<String>("Plataforma EP", "Lendo as tarefas da plataforma EP (uma por uma, com calma: alguns minutos)…", Tela::Ep, "atualizar_ep", String::clone, move |r| match r {
            Ok(m) => {
                set_situacao.set(m);
                recarregar();
            }
            Err(e) => set_situacao.set(e),
        });
    };
    let atualizar_tsp = move |_| {
        set_situacao.set(tarefas::EM_FUNDO.to_owned());
        fundo.rodar::<String>("Tarefa SP", "Lendo o Tarefa SP (Gerenciador de Atividades aberto e logado)…", Tela::Ep, "atualizar_tarefasp", String::clone, move |r| match r {
            Ok(m) => {
                set_situacao.set(m);
                recarregar();
            }
            Err(e) => set_situacao.set(e),
        });
    };
    let conteudo = move || match dados.get() {
        None => view! { <p class="carregando">"Carregando…"</p> }.into_any(),
        Some(Err(e)) => view! { <p class="erro">{e}</p> }.into_any(),
        Some(Ok(v)) => {
            let aguardando_tsp: u32 = v.tarefasp.iter().map(|t| t.aguardando).sum();
            let zeradas_tsp: u32 = v.tarefasp.iter().map(|t| t.zeradas_ia).sum();
            let n_tsp = v.tarefasp.len();
            // celular: as já corrigidas ficam recolhidas (auditoria 19/11)
            let n_corrigidas = v.tarefasp.iter().filter(|t| t.aguardando == 0).count();
            let item_tsp = |t: &ordoc_core::visao::TarefaSpVisao| {
                    let classe = if t.aguardando > 0 { "item vencendo" } else { "item" };
                    let selo = if t.aguardando > 0 {
                        format!("{} aguardando", t.aguardando)
                    } else {
                        "corrigida".to_owned()
                    };
                    let media = t.media.clone().map(|m| format!(" · média {m} pontos")).unwrap_or_default();
                    view! {
                        <article class=classe>
                            <header>
                                <h3>{t.titulo.clone()}</h3>
                                <span class="selo">{selo}</span>
                            </header>
                            <p class="meta">{format!("{} · {} · publicada {} · expira {}", t.turma, t.tipo, t.publicada, t.expira)}</p>
                            <p class="meta">
                                {format!(
                                    "{} entregues, {} só em rascunho, {} questões abertas zeradas pela IA{media}",
                                    t.entregues, t.rascunhos, t.zeradas_ia
                                )}
                            </p>
                        </article>
                    }
            };
            let lista_tsp = v.tarefasp.iter().filter(|t| t.aguardando > 0).map(item_tsp).collect::<Vec<_>>();
            let corrigidas_tsp = v.tarefasp.iter().filter(|t| t.aguardando == 0).map(item_tsp).collect::<Vec<_>>();
            let total: u32 = v.tarefas.iter().map(|t| t.a_avaliar).sum();
            let n = v.tarefas.len();
            let lista = v
                .tarefas
                .into_iter()
                .map(|t| {
                    let link = t.link.clone();
                    let envio = match (t.enviados, t.participantes) {
                        (Some(e), Some(p)) => format!("{e} de {p} enviaram"),
                        (Some(e), None) => format!("{e} enviaram"),
                        _ => String::new(),
                    };
                    let datas = t.datas.join(" · ");
                    view! {
                        <article class="item vencendo">
                            <header>
                                <h3>{t.tarefa.clone()}</h3>
                                <span class="selo destaque">{format!("{} a avaliar", t.a_avaliar)}</span>
                            </header>
                            <p class="meta">{t.curso.clone()}</p>
                            <p class="meta">{envio} " " {datas}</p>
                            <button class="botao" on:click=move |_| abrir_portal("EducacaoProfissional", Some(link.clone()), set_aviso)>
                                "Abrir a tarefa"
                            </button>
                        </article>
                    }
                })
                .collect::<Vec<_>>();
            view! {
                {aviso_fonte(v.fonte)}
                <p class="erro">{move || aviso.get()}</p>
                <h2>{format!("{total} envios esperando avaliação em {n} tarefas")}</h2>
                <p class="explica">
                    "Só contagens: a lista de envios (com nome de aluno) não sai da plataforma. As notas seguem o "
                    "critério que você aprovou; envio duvidoso fica para você decidir."
                </p>
                <div class="lista">{lista}</div>
                <h2>{format!("Tarefa SP: {n_tsp} tarefas publicadas, {aguardando_tsp} respostas aguardando correção")}</h2>
                <p class="meta">
                    <button class="botao" on:click=atualizar_tsp disabled=move || atualizando.get()>
                        "Atualizar do Tarefa SP"
                    </button>
                    " (o Ordoc entra sozinho no Gerenciador pela Sala do Futuro)"
                </p>
                <p class="explica">
                    {format!(
                        "A questão aberta é corrigida pela IA da própria plataforma; {zeradas_tsp} foram zeradas por ela \
                         (em geral resposta copiada da resolução). Revisar é opcional. Só contagens: nome e nota de \
                         aluno não saem do Gerenciador."
                    )}
                </p>
                <div class="lista">{lista_tsp}</div>
                {(n_corrigidas > 0).then(|| view! {
                    <details>
                        <summary>{format!("Tarefas já corrigidas ({n_corrigidas})")}</summary>
                        <div class="lista">{corrigidas_tsp}</div>
                    </details>
                })}
            }
            .into_any()
        }
    };
    view! {
        <p class="meta">
            <button class="botao primario" on:click=atualizar disabled=move || atualizando.get()>
                {move || if atualizando.get() { "Atualizando…" } else { "Atualizar da EP" }}
            </button>
            " " {move || situacao.get()}
        </p>
        {conteudo}
    }
}

// ---------------------------------------------------------------------------------------------
// Painel do aluno (link cifrado por aluno; publicar é outro passo, com o sim do professor)
// ---------------------------------------------------------------------------------------------

/// Gerando os painéis aqui OU lendo a EP em segundo plano (sem sinal derivado: ver `tarefas::Rodando`).
#[derive(Clone, Copy)]
struct Ocupado(ReadSignal<bool>, tarefas::Rodando);

impl Ocupado {
    fn get(&self) -> bool {
        self.0.try_get().unwrap_or(false) || self.1.get()
    }
}

#[component]
fn TelaPainelAlunos() -> impl IntoView {
    let (dados, set_dados) = signal::<Option<Result<VisaoPortalAlunos, String>>>(None);
    let (gerando, set_ocupado) = signal(false);
    let fundo = expect_context::<tarefas::Tarefas>();
    let lendo_ep = fundo.rodando(&["atualizar_painel_alunos"]);
    let ocupado = Ocupado(gerando, lendo_ep);
    let (situacao, set_situacao) = signal(String::new());
    let rodar = move |comando: &'static str, msg: &'static str| {
        if comando == "atualizar_painel_alunos" {
            set_situacao.set(tarefas::EM_FUNDO.to_owned());
            fundo.rodar::<VisaoPortalAlunos>(
                "Painel do aluno",
                msg,
                Tela::PainelAlunos,
                comando,
                |v| format!("{} painel(is) gerado(s)", v.alunos),
                move |r| {
                    set_situacao.set(String::new());
                    set_dados.set(Some(r));
                },
            );
            return;
        }
        set_ocupado.set(true);
        set_situacao.set(msg.to_owned());
        spawn_local(async move {
            let r = chamar::<VisaoPortalAlunos>(comando, Nada {}).await;
            set_situacao.set(String::new());
            set_dados.set(Some(r));
            set_ocupado.set(false);
        });
    };
    rodar("gerar_painel_alunos", "Gerando os painéis…");
    // endereço do site (24/11/2026): antes só editando o arquivo de configuração
    let (endereco, set_endereco) = signal(String::new());
    // a lista com nomes e links só existe depois do toque (24/11/2026): 94 nomes num <details> fechado ainda iam para
    // a árvore de acessibilidade e a derrubavam; e nome de aluno não fica na tela sem o professor pedir
    let mostrar_links = RwSignal::new(false);
    let salvar_endereco = move |_| {
        #[derive(Serialize)]
        struct Url {
            url: String,
        }
        let url = endereco.get_untracked();
        set_situacao.set("Salvando o endereço…".to_owned());
        spawn_local(async move {
            match chamar::<String>("painel_alunos_endereco", Url { url }).await {
                Ok(_) => rodar("gerar_painel_alunos", "Gerando os painéis com o endereço novo…"),
                Err(e) => set_situacao.set(e),
            }
        });
    };
    // três passos com a situação de cada um (25/11/2026: "o link do aluno não funciona direito e não está intuitivo";
    // o site publicado estava um dia e meio atrás dos dados do aparelho e a tela não dizia)
    let resultado = move || match dados.get() {
        None => view! { <p class="carregando">"Carregando…"</p> }.into_any(),
        Some(Err(e)) => view! { <p class="erro">{e}</p> }.into_any(),
        Some(Ok(v)) => {
            let exemplo = v.fonte == "exemplo";
            let lido = v.lido_em_ms.map(data_hora_local);
            let publicado = v.publicado_em.clone();
            let atrasado = match (&lido, &publicado) {
                (Some(l), Some(p)) => l > p,
                (Some(_), None) => true,
                _ => false,
            };
            let dias = v.lido_em_ms.map(|ms| ((js_sys::Date::now() - ms as f64) / 86_400_000.0).floor() as i64);
            let (cor1, txt1) = match (&lido, exemplo) {
                (_, true) => ("regua-vermelha", "Ainda não lido: são alunos FICTÍCIOS do exemplo.".to_owned()),
                (Some(l), _) if dias.unwrap_or(0) > 2 => (
                    "regua-amarela",
                    format!("Lido em {l}, há {} dias ({} alunos): leia de novo para os alunos verem o que entregaram depois.", dias.unwrap_or(0), v.alunos),
                ),
                (Some(l), _) => ("regua-verde", format!("Lido em {l} ({} alunos).", v.alunos)),
                (None, _) => ("regua-amarela", format!("{} alunos (data da leitura desconhecida).", v.alunos)),
            };
            let (cor2, txt2) = if exemplo {
                ("regua-vermelha", "Leia a plataforma primeiro.".to_owned())
            } else if v.url_base.is_empty() {
                ("regua-vermelha", "Sem endereço do site: escreva em Como funciona e ajustes.".to_owned())
            } else if atrasado {
                (
                    "regua-amarela",
                    match &publicado {
                        Some(p) => format!("Publicado em {p}, ANTES da última leitura: os alunos veem dados velhos. Ligue o cabo e peça ao Claude para publicar (só com o seu sim)."),
                        None => "Ainda não publicado deste aparelho: ligue o cabo e peça ao Claude para publicar (só com o seu sim).".to_owned(),
                    },
                )
            } else {
                ("regua-verde", format!("Publicado em {} em {}.", publicado.clone().unwrap_or_default(), v.url_base))
            };
            let erros = v.erros.clone();
            let avisos = v.avisos.clone();
            let todos: String = v.links.iter().map(|l| format!("{} ({}): {}", l.nome, l.turma, l.link)).collect::<Vec<_>>().join("\n");
            let total_links = v.links.len();
            let lista_links = v.links.clone();
            let linhas = move || lista_links
                .iter()
                .map(|l| {
                    let link = l.link.clone();
                    view! {
                        <li>
                            <span class="nome-aluno">{l.nome.clone()}</span>" · " {l.turma.clone()} " "
                            <button class="chip" on:click=move |_| copiar(&link)>"Copiar link"</button>
                        </li>
                    }
                })
                .collect_view();
            // stepper (v2, fase 5): 1 Ler → 2 Publicar → 3 Mandar os links; a etapa 3 avisa enquanto a 2 não estiver em dia
            let publicado_ok = cor2 == "regua-verde";
            let estados = crate::pecas::estados_em_ordem(&[cor1 == "regua-verde", publicado_ok, false]);
            let etapas = vec![
                ("Ler".to_owned(), estados[0]),
                ("Publicar (com o seu sim)".to_owned(), estados[1]),
                ("Mandar os links".to_owned(), estados[2]),
            ];
            view! {
                <crate::pecas::Etapas itens=etapas/>
                <ol class="passos">
                    <li class=format!("passo {cor1}")>
                        <strong>"1. Ler a plataforma EP"</strong>
                        <span>{txt1}</span>
                        <button class="botao primario" disabled=move || ocupado.get()
                            on:click=move |_| rodar("atualizar_painel_alunos", "Lendo a plataforma EP, disciplina por disciplina (de 5 a 15 minutos)…")>
                            "Ler agora"
                        </button>
                    </li>
                    <li class=format!("passo {cor2}")>
                        <strong>"2. Publicar o site"</strong>
                        <span>{txt2}</span>
                    </li>
                    <li class="passo">
                        <strong>"3. Mandar o link de cada aluno"</strong>
                        <span>"Copie e mande pelo canal da escola (cada link é só daquele aluno; não mostre em tela compartilhada)."</span>
                        {(!publicado_ok).then(|| view! {
                            <span class="aviso-etapa">"⏳ Antes, termine a etapa 2: sem o site publicado em dia, o aluno abre o link e vê dados velhos ou nada."</span>
                        })}
                        <button class="chip" on:click=move |_| mostrar_links.update(|m| *m = !*m)>
                            {move || if mostrar_links.get() { "Esconder os links".to_owned() } else { format!("Mostrar os links ({total_links})") }}
                        </button>
                        {move || mostrar_links.get().then(|| {
                            let todos = todos.clone();
                            view! {
                                <button class="chip" on:click=move |_| copiar(&todos)>"Copiar todos"</button>
                                <ul class="lista-links">{linhas()}</ul>
                            }
                        })}
                    </li>
                </ol>
                {(!avisos.is_empty()).then(|| view! {
                    <div class="aviso"><b>"Avisos da leitura:"</b><ul>{avisos.into_iter().map(|e| view! { <li>{e}</li> }).collect_view()}</ul></div>
                })}
                {(!erros.is_empty()).then(|| view! {
                    <div class="aviso"><b>"Não gerados:"</b><ul>{erros.into_iter().map(|e| view! { <li>{e}</li> }).collect_view()}</ul></div>
                })}
                <details class="topico">
                    <summary><span class="topico-nome">"Como funciona e ajustes"</span></summary>
                    <p class="dica">"Por matéria e por registro de aula, o aluno vê: verde (entregou), amarelo (liberado para reenviar), "
                        "vermelho (ainda não fez), cinza (ainda não liberada), a nota, os Pause e Responda, as faltas e uma "
                        "estimativa de média. O site guarda só texto cifrado e sem nome; a chave vai no link, depois do #, e "
                        "nunca chega ao servidor."</p>
                    <details class="topico">
                        <summary><span class="topico-nome">"Detalhes técnicos"</span></summary>
                        <p class="dica">{format!("Versão dos links: {} (aumente no portal-alunos-config.json se um link vazar). Site gerado em: ", v.versao)}<code>{v.pasta_site.clone()}</code></p>
                    </details>
                    <div class="chips">
                        <input type="url" placeholder="endereço do site (ex.: usuario.github.io/painel)"
                            aria-label="Endereço do site do painel" autocomplete="off" autocapitalize="off" spellcheck="false"
                            prop:value=move || endereco.get() on:input=move |ev| set_endereco.set(event_target_value(&ev)) />
                        <button class="chip" disabled=move || ocupado.get() on:click=salvar_endereco>"Salvar o endereço"</button>
                    </div>
                    <button class="chip" disabled=move || ocupado.get()
                        on:click=move |_| rodar("gerar_painel_alunos", "Gerando os painéis…")>
                        "Gerar de novo (sem ler a plataforma)"
                    </button>
                </details>
            }.into_any()
        }
    };
    view! {
        <section>
            <p class="explica">"Cada aluno abre um link só dele e vê o que entregou, o que falta e as faltas. Três passos:"</p>
            <p class="dica">{move || situacao.get()}</p>
            {resultado}
        </section>
    }
}

/// "AAAA-MM-DD HH:MM" no fuso do aparelho (o mesmo formato do aviso de publicação do PC).
fn data_hora_local(ms: i64) -> String {
    let d = js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(ms as f64));
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}",
        d.get_full_year(),
        d.get_month() + 1,
        d.get_date(),
        d.get_hours(),
        d.get_minutes()
    )
}

// ---------------------------------------------------------------------------------------------
// Revisar: telemetria do app (o Univo lê o mesmo resumo para aprender e prestar contas)
// ---------------------------------------------------------------------------------------------

/// A frase do Diagnóstico para quem não é da área: (cor, ícone, texto).
fn resumo_diagnostico(total: u32, erros: u32, dias: i64) -> (&'static str, &'static str, String) {
    if total == 0 {
        ("neutro", "•", format!("O app ainda não registrou uso nos últimos {dias} dias."))
    } else if erros == 0 {
        ("verde", "✓", format!("Tudo funcionando: {total} ações nos últimos {dias} dias, nenhuma com erro."))
    } else if erros * 10 <= total {
        ("amarelo", "⏳", format!("Quase tudo certo: {erros} de {total} ações deram erro nos últimos {dias} dias. Veja o que olhar primeiro."))
    } else {
        ("vermelho", "!", format!("Atenção: {erros} de {total} ações deram erro nos últimos {dias} dias. Veja o que olhar primeiro."))
    }
}

#[component]
fn TelaRevisar() -> impl IntoView {
    let pasta = carregar::<String>("pasta_dados");
    let (dados, set_dados) = signal::<Option<Result<VisaoTelemetria, String>>>(None);
    spawn_local(async move { set_dados.set(Some(chamar::<VisaoTelemetria>("telemetria", Nada {}).await)) });
    let conteudo = move || match dados.get() {
        None => view! { <p class="carregando">"Carregando…"</p> }.into_any(),
        Some(Err(e)) => view! { <p class="erro">{e}</p> }.into_any(),
        Some(Ok(v)) => {
            let atencao = v.atencao.clone();
            let linhas = v
                .eventos
                .iter()
                .map(|e| {
                    view! {
                        <tr>
                            <td><code>{e.evento.clone()}</code></td>
                            <td>{e.vezes}</td>
                            <td>{e.erros}</td>
                            <td>{e.ultima_vez.clone()}</td>
                            <td>{e.ultimo_erro.clone()}</td>
                        </tr>
                    }
                })
                .collect_view();
            view! {
                <div class="cartao">
                    // resumo humano (v2, fase 7): cor + ícone + texto; a tabela técnica fica recolhida
                    {
                        let (cor, icone, frase) = resumo_diagnostico(v.total, v.erros, v.dias);
                        view! { <p class=format!("resumo-diag {cor}")><span aria-hidden="true">{icone}</span>" "{frase}</p> }
                    }
                    {(!atencao.is_empty()).then(|| view! {
                        <div class="aviso"><b>"Olhar primeiro:"</b><ul>{atencao.into_iter().map(|e| view! { <li>{e}</li> }).collect_view()}</ul></div>
                    })}
                    <details class="topico">
                        <summary><span class="topico-nome">"Detalhes técnicos"</span></summary>
                        <p>"Últimos " {v.dias} " dias: " <b>{v.total}</b> " usos, " <b>{v.erros}</b> " com erro."</p>
                        <table class="tabela">
                            <thead><tr><th>"Evento"</th><th>"Vezes"</th><th>"Erros"</th><th>"Última vez"</th><th>"Último erro"</th></tr></thead>
                            <tbody>{linhas}</tbody>
                        </table>
                        <p class="dica">"Resumo para o Univo (sem dado de aluno): " <code>{v.arquivo_univo.clone()}</code></p>
                    </details>
                </div>
            }.into_any()
        }
    };
    view! {
        <section>
            <h2>"Revisar: o que o app fez"</h2>
            <p class="dica">"Telemetria do próprio Ordoc: cada botão de atualizar, cada pedido à IA (só a intenção entendida, "
                "nunca o texto) e cada painel gerado, com tempo e erro. Nada de aluno, nome, nota ou senha. O Univo lê o "
                "resumo para aprender e prestar contas; nada sai do computador por aqui."</p>
            {conteudo}
            // a pasta de dados saiu da tela Portais (jargão fica só no Modo técnico, v2 fase 7)
            <p class="meta">
                "Pasta de dados (os leitores e scripts gravam aqui painel.json, pedidos.json e efape.json): "
                <span class="mono">{move || pasta.get().and_then(Result::ok).unwrap_or_default()}</span>
            </p>
        </section>
    }
}

// ---------------------------------------------------------------------------------------------
// Oportunidades (concursos, processos seletivos, Banco de Talentos, aplicação de provas, atribuição)
// ---------------------------------------------------------------------------------------------

fn abrir_oportunidade(link: String, aviso: WriteSignal<String>) {
    #[derive(Serialize)]
    struct Args {
        link: String,
    }
    spawn_local(async move {
        match chamar::<()>("abrir_oportunidade", Args { link }).await {
            Ok(()) => aviso.set(String::new()),
            Err(e) => aviso.set(e),
        }
    });
}

/// Dias de hoje até "AAAA-MM-DD" (sem calendário: conta pela data civil).
fn dias_ate(fim: &str, hoje: &str) -> Option<i64> {
    let civil = |s: &str| -> Option<i64> {
        let a: i64 = s.get(0..4)?.parse().ok()?;
        let m: i64 = s.get(5..7)?.parse().ok()?;
        let d: i64 = s.get(8..10)?.parse().ok()?;
        let (a2, m2) = if m <= 2 { (a - 1, m + 9) } else { (a, m - 3) };
        let era = a2.div_euclid(400);
        let yoe = a2 - era * 400;
        let doy = (153 * m2 + 2) / 5 + d - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        Some(era * 146_097 + doe)
    };
    Some(civil(fim)? - civil(hoje)?)
}

#[component]
fn TelaOportunidades() -> impl IntoView {
    let (dados, set_dados) = signal::<Option<Result<VisaoOportunidades, String>>>(None);
    let recarregar = move || {
        spawn_local(async move { set_dados.set(Some(chamar::<VisaoOportunidades>("oportunidades", Nada {}).await)) });
    };
    recarregar();
    let (aviso, set_aviso) = signal(String::new());
    let fundo = expect_context::<tarefas::Tarefas>();
    let atualizando = fundo.rodando(&["atualizar_oportunidades"]);
    let (situacao, set_situacao) = signal(String::new());
    let (so_area, set_so_area) = signal(true);
    // celular: a lista começa curta (auditoria 19/11: a tela tinha 57 alturas de tela)
    let (limite, set_limite) = signal(10usize);
    // "Meus concursos" (Vou me inscrever): estado compartilhado entre a seção e os botões da lista
    let meus = concursos::novo_estado();
    let aviso_meus = RwSignal::new(String::new());
    let atualizar = move |_| {
        set_situacao.set(tarefas::EM_FUNDO.to_owned());
        fundo.rodar::<String>("Oportunidades", "Lendo o Portal de Concursos, o Centro Paula Souza e o Banco de Talentos…", Tela::Oportunidades, "atualizar_oportunidades", String::clone, move |r| match r {
            Ok(m) => {
                set_situacao.set(m);
                recarregar();
            }
            Err(e) => set_situacao.set(e),
        });
    };
    let conteudo = move || match dados.get() {
        None => view! { <p class="carregando">"Carregando…"</p> }.into_any(),
        Some(Err(e)) => view! { <p class="erro">{e}</p> }.into_any(),
        Some(Ok(v)) => {
            let hoje = v.lido_em.get(0..10).unwrap_or_default().to_owned();
            let total = v.itens.len();
            let da_area = v.itens.iter().filter(|o| o.da_area).count();
            let perto = v.itens.iter().filter(|o| o.da_area && o.perto).count();
            let cidades = if v.cidades.is_empty() {
                "nenhuma cidade no perfil ainda (ponha as cidades das suas escolas no arquivo abaixo)".to_owned()
            } else {
                v.cidades.join(", ")
            };
            let arquivo = v.arquivo_perfil.clone();
            let mostrar = so_area.get();
            let filtrados: Vec<_> = v.itens.into_iter().filter(|o| !mostrar || o.da_area).collect();
            let n_filtrados = filtrados.len();
            let ate = limite.get().min(n_filtrados);
            let lista = filtrados
                .into_iter()
                .take(ate)
                .map(|o| {
                    let prazo = o
                        .fim
                        .as_deref()
                        .map(|f| match dias_ate(f, &hoje) {
                            Some(0) => format!("inscrição até HOJE ({f})"),
                            Some(1) => format!("inscrição até amanhã ({f})"),
                            Some(n) if n > 1 => format!("inscrição até {f} ({n} dias)"),
                            _ => format!("inscrição até {f}"),
                        })
                        .unwrap_or_else(|| "sem data na lista (ver o edital)".to_owned());
                    let urgente = o.fim.as_deref().and_then(|f| dias_ate(f, &hoje)).is_some_and(|n| n <= 3);
                    let classe = if urgente { "item vencendo" } else { "item" };
                    let selo = match o.tipo.as_str() {
                        "concurso" => "concurso",
                        "banco_de_talentos" => "Banco de Talentos",
                        _ => "processo seletivo",
                    };
                    let mut meta = vec![o.orgao.clone()];
                    if !o.local.is_empty() {
                        meta.push(o.local.clone());
                    }
                    if o.perto {
                        meta.push("perto de uma escola sua".to_owned());
                    }
                    let extra = [
                        Some(format!("taxa: {}", o.taxa)),
                        o.salario.clone().map(|s| format!("salário {s}")),
                        o.vagas.map(|n| format!("{n} vagas")),
                        o.escolaridade.clone(),
                    ]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join(" · ");
                    let link = o.link.clone();
                    let destino = o.destino.clone();
                    let id_meu = concursos::de_oportunidade(&o).id;
                    let id_meu2 = id_meu.clone();
                    let para_acompanhar = o.clone();
                    view! {
                        <article class=classe>
                            <header>
                                <h3>{o.titulo.clone()}</h3>
                                <span class="selo">{selo}</span>
                            </header>
                            <p class="meta"><b>{prazo}</b></p>
                            <button class="botao" on:click=move |_| abrir_oportunidade(link.clone(), set_aviso)>
                                "Abrir edital e inscrição"
                            </button>
                            " "
                            <button
                                class="botao"
                                disabled=move || concursos::acompanha(meus, &id_meu)
                                on:click=move |_| concursos::vou_me_inscrever(meus, &para_acompanhar, aviso_meus)
                            >
                                {move || if concursos::acompanha(meus, &id_meu2) { "Acompanhando ✓" } else { "Vou me inscrever" }}
                            </button>
                            <details>
                                <summary>"Detalhes"</summary>
                                <p class="meta">{meta.join(" · ")}</p>
                                <p class="meta">{extra}</p>
                                <p class="meta">{format!("Fonte: {}", o.fonte)}</p>
                                <p class="meta mono">{format!("vai para {destino}")}</p>
                            </details>
                        </article>
                    }
                })
                .collect::<Vec<_>>();
            let canais = v
                .canais
                .into_iter()
                .map(|c| {
                    let link = c.link.clone();
                    let destino = c.destino.clone();
                    view! {
                        <article class="item">
                            <header>
                                <h3>{c.nome.clone()}</h3>
                                <span class="selo">{c.confianca.clone()}</span>
                            </header>
                            <p class="meta">{c.para_que.clone()}</p>
                            <button class="botao" on:click=move |_| abrir_oportunidade(link.clone(), set_aviso)>
                                "Abrir o site oficial"
                            </button>
                            <details>
                                <summary>"Detalhes"</summary>
                                <p class="explica">{c.observacao.clone()}</p>
                                <p class="meta mono">{format!("vai para {destino}")}</p>
                            </details>
                        </article>
                    }
                })
                .collect::<Vec<_>>();
            view! {
                {aviso_fonte(v.fonte)}
                <p class="erro">{move || aviso.get()}</p>
                <p class="erro">{move || aviso_meus.get()}</p>
                <link_oportunidade::EntenderLink meus=meus aviso=aviso_meus/>
                <concursos::MeusConcursos estado=meus aviso=aviso_meus/>
                // fase 3 (27/11/2026): uma linha só, recolhida, depois de Meus concursos (antes dele: +1 rolagem, regra 11)
                <details class="cartao preencher-cadastro">
                    <summary>"✍️ Preencher cadastro com o Ordoc (formulário aberto)"</summary>
                    <cadastro::PreencherFormulario/>
                    <cadastro::MeusDadosCadastro/>
                </details>
                <h2>{format!("{total} inscrições abertas · {da_area} na sua área · {perto} perto das suas escolas")}</h2>
                <p class="meta">{format!("Lido em {}", if v.lido_em.is_empty() { "nunca".to_owned() } else { v.lido_em.clone() })}</p>
                <div class="chips">
                    <button class="chip" class:sel=move || so_area.get() on:click=move |_| { set_so_area.set(true); set_limite.set(10); }>
                        {format!("Da minha área ({da_area})")}
                    </button>
                    <button class="chip" class:sel=move || !so_area.get() on:click=move |_| { set_so_area.set(false); set_limite.set(10); }>
                        {format!("Todas ({total})")}
                    </button>
                </div>
                <details>
                    <summary>"Como funciona"</summary>
                    <p class="explica">
                        {format!("Cidades das suas escolas: {cidades}. Perfil (áreas e cidades): {arquivo}")}
                    </p>
                    <p class="explica">
                        "A inscrição é sempre sua, no site oficial: o Ordoc mostra prazo, taxa e o link e abre o site numa "
                        "janela separada, sem a sessão da SED. Pagar taxa ou enviar documento só com você na tela."
                    </p>
                </details>
                <div class="lista">{lista}</div>
                {(ate < n_filtrados).then(|| view! {
                    <button class="botao largo" on:click=move |_| set_limite.update(|l| *l += 20)>
                        {format!("Mostrar mais ({} de {n_filtrados})", ate)}
                    </button>
                })}
                <details>
                    <summary>"Aplicação de provas, Banco de Talentos e atribuição"</summary>
                    <p class="explica">
                        "Regras para quem trabalha na rede estadual. \"provável\" = notícia ou edital antigo: confira no site."
                    </p>
                    <div class="lista">{canais}</div>
                </details>
            }
            .into_any()
        }
    };
    view! {
        <p class="meta">
            <button class="botao primario" on:click=atualizar disabled=move || atualizando.get()>
                {move || if atualizando.get() { "Atualizando…" } else { "Atualizar oportunidades" }}
            </button>
            " " {move || situacao.get()}
        </p>
        {conteudo}
    }
}

// ---------------------------------------------------------------------------------------------
// Portais
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
struct PortalVisao {
    id: String,
    nome: String,
    perfil: String,
    #[allow(dead_code)]
    url: String,
    #[serde(default)]
    descricao: String,
}

/// Login de um portal (aprendido pelo uso: o Ordoc não consulta o portal só para saber).
#[derive(Debug, Clone, Deserialize)]
struct EstadoPortalV {
    id: String,
    cor: String,
    texto: String,
}

/// O login de cada portal, visto por todas as telas (o menu mostra o ponto; cada sistema, o selo). Aprendido pelo
/// uso: o Ordoc não consulta portal só para saber (regra 9).
#[derive(Clone, Copy)]
struct EstadosPortais(RwSignal<Vec<EstadoPortalV>>);

impl EstadosPortais {
    fn novo() -> Self {
        let e = EstadosPortais(RwSignal::new(Vec::new()));
        e.ler();
        // uma cor mudou (leitura, portal aberto já logado, login feito ou caído): redesenha
        crate::ponte::ouvir("portal-estado", move |_| e.ler());
        crate::ponte::ouvir("portal-logado", move |_| e.ler());
        e
    }

    fn ler(self) {
        let s = self.0;
        spawn_local(async move {
            if let Ok(v) = chamar::<Vec<EstadoPortalV>>("portais_estado", ()).await {
                s.set(v);
            }
        });
    }

    /// (cor, texto) do portal.
    fn de(self, id: &str) -> Option<(String, String)> {
        self.0.with(|v| v.iter().find(|e| e.id == id).map(|e| (e.cor.clone(), e.texto.clone())))
    }
}

/// Topo de cada sistema: o login (verde, cinza ou vermelho) e, se não estiver verde, "Entrar em …" (faz o login e volta
/// sozinho). Navegar no site original é só pela tela Portais. Cinza não tranca nada: o que o Ordoc já leu continua na
/// tela, e a próxima leitura pede o login se ele tiver caído.
#[component]
fn SeloSistema(portais: &'static [(&'static str, &'static str)]) -> impl IntoView {
    let estados = expect_context::<EstadosPortais>();
    let (aviso, set_aviso) = signal(String::new());
    let linhas = portais
        .iter()
        .map(|&(id, nome)| {
            let cor = move || estados.de(id).map(|(c, _)| c).unwrap_or_else(|| "cinza".to_owned());
            let texto = move || estados.de(id).map(|(_, t)| t).unwrap_or_else(|| "ainda não usado".to_owned());
            view! {
                <div class="sistema-login">
                    // na faixa, só o estado curto; o texto completo ("usado há 3 h...") fica no title
                    <span class=move || format!("login {}", cor()) title=texto>
                        {move || format!("{nome}: {}", match cor().as_str() {
                            "verde" => "conectado",
                            "vermelho" => "entrar de novo",
                            _ => "conferir",
                        })}
                    </span>
                    // navegar no site é só pela tela Portais; aqui é só o login, e o Ordoc volta sozinho
                    {move || (cor() != "verde").then(|| view! {
                        <button class="botao entrar" title=format!("Entrar em {nome}") on:click=move |_| entrar_no_portal(id, set_aviso)>
                            "Entrar"
                        </button>
                    })}
                </div>
            }
        })
        .collect::<Vec<_>>();
    view! {
        <div class="selo-sistema">{linhas}</div>
        <p class="erro">{move || aviso.get()}</p>
    }
}

/// Os sistemas do "Entrar em todos", na mesma ordem do app (`ENTRAR_EM_TODOS` em `comandos.rs`).
pub(crate) const SISTEMAS_COM_LOGIN: [(&str, &str); 7] = [
    ("SalaDoFuturo", "Sala do Futuro"),
    ("EducacaoProfissional", "Educação Profissional"),
    ("DiarioProfessor", "Diário de Classe"),
    ("Sed", "SED"),
    ("AvaEfape", "EFAPE"),
    ("SouSp", "SOU SP"),
    ("Outlook", "Outlook (Microsoft)"),
];

/// "Entrar em todos os sistemas" (pedido de 25/11/2026): um toque, e o Ordoc abre um sistema de cada vez só para o
/// login e passa para o próximo sozinho. Mostra em letras grandes quais já estão prontos e quais faltam.
#[component]
fn EntrarEmTodos() -> impl IntoView {
    let estados = expect_context::<EstadosPortais>();
    let (andamento, set_andamento) = signal(String::new());
    let (rodando, set_rodando) = signal(false);
    let (relato, set_relato) = signal(Vec::<String>::new());
    crate::ponte::ouvir("entrar-todos", move |v| {
        let fim = v.get("fim").and_then(|f| f.as_bool()).unwrap_or(true);
        if fim {
            set_andamento.set(String::new());
            return;
        }
        let i = v.get("indice").and_then(|n| n.as_u64()).unwrap_or(0);
        let t = v.get("total").and_then(|n| n.as_u64()).unwrap_or(0);
        let nome = v.get("nome").and_then(|n| n.as_str()).unwrap_or("").to_owned();
        set_andamento.set(format!("Entrando ({i} de {t}): {nome}. Se pedir senha, digite e o Ordoc segue sozinho."));
    });
    let faltam = move || {
        SISTEMAS_COM_LOGIN
            .iter()
            .filter(|(id, _)| estados.de(id).map(|(c, _)| c != "verde").unwrap_or(true))
            .map(|(_, nome)| *nome)
            .collect::<Vec<_>>()
    };
    let comecar = move |_| {
        set_rodando.set(true);
        set_relato.set(Vec::new());
        spawn_local(async move {
            let r = chamar::<Vec<String>>("entrar_em_todos", ()).await;
            set_rodando.set(false);
            set_andamento.set(String::new());
            estados.ler();
            set_relato.set(match r {
                Ok(v) => v,
                Err(e) => vec![e],
            });
        });
    };
    let parar = move |_| {
        spawn_local(async move {
            let _ = chamar::<()>("entrar_em_todos_parar", ()).await;
        });
        set_andamento.set("Vai parar antes do próximo sistema.".to_owned());
    };
    view! {
        <section class="entrar-todos">
            {move || {
                let f = faltam();
                if f.is_empty() {
                    view! { <p class="ok grande">"Você está dentro de todos os sistemas."</p> }.into_any()
                } else {
                    view! {
                        <p class="grande">{format!("Falta entrar em {}: {}.", f.len(), f.join(", "))}</p>
                    }
                        .into_any()
                }
            }}
            {move || {
                if rodando.get() {
                    view! { <button class="botao grande" on:click=parar>"Parar"</button> }.into_any()
                } else if !faltam().is_empty() {
                    view! { <button class="botao primario grande" on:click=comecar>"Entrar em todos os sistemas"</button> }
                        .into_any()
                } else {
                    ().into_any()
                }
            }}
            <p class="meta">{move || andamento.get()}</p>
            <ul>{move || relato.get().into_iter().map(|l| view! { <li>{l}</li> }).collect::<Vec<_>>()}</ul>
        </section>
    }
}

/// Atalho para uma tela, com o que ela faz.
fn atalho(tela: Tela, nome: &'static str, dica: &'static str) -> impl IntoView {
    let ir = use_context::<WriteSignal<Tela>>();
    view! {
        <button class="atalho" on:click=move |_| { if let Some(ir) = ir { ir.set(tela); } }>
            <strong>{nome}</strong>
            <span>{dica}</span>
        </button>
    }
}

/// Leva a tela até o cartão (P12, 24/11/2026: na tela SED a Atribuição pedia 4-5 rolagens no A12).
fn ir_para(id: &str) {
    if let Some(el) = web_sys::window().and_then(|w| w.document()).and_then(|d| d.get_element_by_id(id)) {
        el.scroll_into_view();
    }
}

/// "Nesta tela": um toque leva a cada cartão de uma tela longa.
fn nesta_tela(itens: &'static [(&'static str, &'static str)]) -> impl IntoView {
    view! {
        <div class="chips nesta-tela">
            <span class="meta">"Nesta tela:"</span>
            {itens.iter().map(|&(id, nome)| view! { <button class="chip" on:click=move |_| ir_para(id)>{nome}</button> }).collect::<Vec<_>>()}
        </div>
    }
}

/// O que o Ordoc ainda não lê de um sistema: dito com todas as letras, com o caminho pelo site original.
fn ainda_nao(itens: &'static [&'static str]) -> impl IntoView {
    view! {
        <article class="item">
            <header><h3>"Ainda não está no Ordoc"</h3></header>
            <ul>{itens.iter().map(|i| view! { <li>{*i}</li> }).collect::<Vec<_>>()}</ul>
            <p class="meta">"Enquanto isso, abra o site original pela tela Portais: ele abre aqui dentro, com o seu login."</p>
        </article>
    }
}

#[component]
fn TelaSed() -> impl IntoView {
    // 25/11/2026: como a SED, separada por tópicos com os nomes de lá; cada um abre ao tocar (antes vinha tudo junto)
    let (aviso_sed, set_aviso_sed) = signal(String::new());
    view! {
        <h2 class="sdf-titulo">"Aplicativos da SED"</h2>
        <p class="meta">"Toque num cartão para abrir. Os nomes são os mesmos do menu da SED."</p>
        <div class="topicos grade-apps">
            <details class="topico">
                <summary><span class="topico-nome">"Diário de Classe"</span><span class="meta">"chamada, registro das aulas e frequência"</span></summary>
                <div>
                    {atalho(Tela::Diario, "Diário de Classe", "chamada e registro das aulas, com o Pôr em dia dos 5 dias do prazo")}
                    {atalho(Tela::Notas, "Frequência e risco", "faltas por número da chamada e quem está em risco")}
                </div>
            </details>
            <details class="topico">
                <summary><span class="topico-nome">"Professor Presente"</span><span class="meta">"a cor de cada dia e as aulas que ficaram brancas"</span></summary>
                <CartaoPresenca/>
            </details>
            <details class="topico">
                <summary><span class="topico-nome">"Avaliação de Desempenho"</span><span class="meta">"o farol e o que falta"</span></summary>
                <CartaoAvaliacao/>
            </details>
            <details class="topico">
                <summary><span class="topico-nome">"Atribuição de Aulas"</span><span class="meta">"fase atual, atribuição online e cadastro emergencial"</span></summary>
                <CartaoAtribuicao/>
            </details>
            <details class="topico">
                <summary><span class="topico-nome">"Bonificação por Resultados"</span><span class="meta">"ciclo, atribuições com meta e metas por turma"</span></summary>
                <CartaoBonus/>
            </details>
            // Boletins (v2, fase 4): ainda não lido pelo Ordoc; o cartão abre a SED aqui dentro, sem endereço inventado
            <details class="topico">
                <summary><span class="topico-nome">"Boletins"</span><span class="meta">"notas e frequência por bimestre"</span></summary>
                <p>"O boletim dos estudantes fica na SED. O Ordoc ainda não lê o boletim: abre a SED aqui dentro, com o seu login, e você procura \"Boletim\" no menu dela."</p>
                <button class="botao" on:click=move |_| abrir_portal("Sed", None, set_aviso_sed)>"Abrir a SED"</button>
                <p class="erro">{move || aviso_sed.get()}</p>
            </details>
        </div>
    }
}

/// Bonificação por Resultados (P6, 24/11/2026): o ciclo e as atribuições com meta, lidos da SED.
#[component]
fn CartaoBonus() -> impl IntoView {
    let (aviso, set_aviso) = signal(String::new());
    let (dados, set_dados) = signal::<Option<Result<VisaoBonus, String>>>(None);
    let recarregar = move || {
        spawn_local(async move { set_dados.set(Some(chamar::<VisaoBonus>("bonus", Nada {}).await)) });
    };
    recarregar();
    let fundo = expect_context::<tarefas::Tarefas>();
    let lendo = fundo.rodando(&["atualizar_bonus"]);
    let (situacao, set_situacao) = signal(String::new());
    let ler = move |_| {
        set_situacao.set(tarefas::EM_FUNDO.to_owned());
        fundo.rodar::<String>("Bônus", "Lendo a Bonificação por Resultados na SED…", Tela::Sed, "atualizar_bonus", String::clone, move |r| match r {
            Ok(m) => {
                set_situacao.set(m);
                recarregar();
            }
            Err(e) => set_situacao.set(e),
        });
    };
    let corpo = move || match dados.get() {
        Some(Ok(v)) if !v.linhas.is_empty() || !v.ciclo.is_empty() => view! {
            {(!v.ciclo.is_empty()).then(|| view! { <p class="detalhe">{format!("Ciclo {}", v.ciclo)}</p> })}
            <ul>{v.linhas.iter().map(|l| view! { <li>{l.clone()}</li> }).collect::<Vec<_>>()}</ul>
            {(!v.metas.is_empty()).then(|| {
                let n = v.metas.len();
                view! {
                    <details>
                        <summary>{format!("Metas por turma ({n})")}</summary>
                        <ul>{v.metas.iter().map(|l| view! { <li>{l.clone()}</li> }).collect::<Vec<_>>()}</ul>
                    </details>
                }
            })}
        }
        .into_any(),
        Some(Err(e)) => view! { <p class="erro">{e}</p> }.into_any(),
        _ => view! { <p class="meta">"Toque em \"Ver o bônus\" para o Ordoc ler na SED."</p> }.into_any(),
    };
    view! {
        <article class="item" id="cartao-bonus">
            <header>
                <h3>"Bônus (Bonificação por Resultados)"</h3>
                <button class="botao" on:click=ler disabled=move || lendo.get()>
                    {move || if lendo.get() { "Lendo…" } else { "Ver o bônus" }}
                </button>
            </header>
            {corpo}
            <p class="meta">{move || situacao.get()}</p>
            <button class="chip" on:click=move |_| abrir_portal("Sed", Some("https://sed.educacao.sp.gov.br/SedBonusH/ConsultarMetasPorDocente/Index".to_owned()), set_aviso)>"Abrir o bônus na SED"</button>
            <p class="erro">{move || aviso.get()}</p>
        </article>
    }
}

/// Contracheques do SOU SP (P6, 24/11/2026): os meses que estão na tela e os que faltam. Nada de valor.
#[component]
fn CartaoContracheques() -> impl IntoView {
    let (aviso, set_aviso) = signal(String::new());
    let (dados, set_dados) = signal::<Option<Result<VisaoContracheques, String>>>(None);
    let recarregar = move || {
        spawn_local(async move { set_dados.set(Some(chamar::<VisaoContracheques>("contracheques", Nada {}).await)) });
    };
    recarregar();
    let fundo = expect_context::<tarefas::Tarefas>();
    let lendo = fundo.rodando(&["atualizar_contracheques"]);
    let (situacao, set_situacao) = signal(String::new());
    let ler = move |_| {
        set_situacao.set(tarefas::EM_FUNDO.to_owned());
        fundo.rodar::<String>("Contracheques", "Lendo os meses no SOU SP…", Tela::SouSp, "atualizar_contracheques", String::clone, move |r| match r {
            Ok(m) => {
                set_situacao.set(m);
                recarregar();
            }
            Err(e) => set_situacao.set(e),
        });
    };
    let corpo = move || match dados.get() {
        Some(Ok(v)) if !v.meses.is_empty() => view! {
            <p>{format!("Na tela do SOU SP: {}", v.meses.join(", "))}</p>
            {(!v.faltando.is_empty()).then(|| view! {
                <p class="detalhe">{format!("Sem contracheque na tela: {}. O SOU SP só mostra alguns meses; os outros se pedem por protocolo (Atendimento ou Fala.SP).", v.faltando.join(", "))}</p>
            })}
        }
        .into_any(),
        Some(Err(e)) => view! { <p class="erro">{e}</p> }.into_any(),
        _ => view! { <p class="meta">"Toque em \"Ver os meses\" para o Ordoc ler a lista no SOU SP."</p> }.into_any(),
    };
    view! {
        <article class="item">
            <header>
                <h3>"Contracheques"</h3>
                <button class="botao" on:click=ler disabled=move || lendo.get()>
                    {move || if lendo.get() { "Lendo…" } else { "Ver os meses" }}
                </button>
            </header>
            {corpo}
            <p class="meta">{move || situacao.get()}</p>
            <p class="meta">"Só a lista de meses: o Ordoc não abre o demonstrativo, não baixa o PDF e não guarda valor nenhum."</p>
            <button class="chip" on:click=move |_| abrir_portal("SouSp", Some("https://servidor.sou.sp.gov.br/esc?id=sousp_pay_stub".to_owned()), set_aviso)>"Abrir Meus contracheques"</button>
            // 24/11/2026: no SOU SP (celular e Edge do PC) a lista de anos e meses vem vazia; o caminho é o protocolo
            <details>
                <summary>"Pedir os contracheques por protocolo"</summary>
                <p class="meta">"Toque longo no texto para copiar, complete os meses e envie você mesmo pelo Atendimento SEDUC ou pelo Fala.SP."</p>
                <textarea class="pedido" readonly rows="5">
                    "Solicito os demonstrativos de pagamento (contracheques) de ____ a ____, que não aparecem em \"Meus "
                    "contracheques\" do SOU SP (a lista de anos e meses está vazia). Preciso deles para conferir o pagamento "
                    "das aulas dadas. Obrigado(a)."
                </textarea>
                <button class="chip" on:click=move |_| abrir_portal("Atendimento", None, set_aviso)>"Abrir o Atendimento SEDUC"</button>
                " "
                {atalho(Tela::Pedidos, "Fala.SP", "protocolos e respostas")}
            </details>
            <p class="erro">{move || aviso.get()}</p>
        </article>
    }
}

/// Atribuição de aulas (pedido de 24/11/2026): o caminho de cada uma, sem o Ordoc gravar nada na SED. Conferido em
/// 24/11 na web: o processo de 2027 é pela SED; um sistema novo ("Conecta") NÃO foi achado em fonte oficial.
#[component]
fn CartaoAtribuicao() -> impl IntoView {
    let (aviso, set_aviso) = signal(String::new());
    let (dados, set_dados) = signal::<Option<Result<VisaoAtribuicao, String>>>(None);
    let recarregar = move || {
        spawn_local(async move { set_dados.set(Some(chamar::<VisaoAtribuicao>("atribuicao", Nada {}).await)) });
    };
    recarregar();
    let fundo = expect_context::<tarefas::Tarefas>();
    let lendo = fundo.rodando(&["atualizar_atribuicao"]);
    let (situacao, set_situacao) = signal(String::new());
    let procurar = move |_| {
        set_situacao.set(tarefas::EM_FUNDO.to_owned());
        fundo.rodar::<String>("Atribuição", "Lendo o menu da SED…", Tela::Sed, "atualizar_atribuicao", String::clone, move |r| match r {
            Ok(m) => {
                set_situacao.set(m);
                recarregar();
            }
            Err(e) => set_situacao.set(e),
        });
    };
    let fase = move || match dados.get() {
        Some(Ok(v)) if !v.fase.is_empty() => view! {
            <p class="meta">"O que a página de atribuição da SED mostra agora:"</p>
            <ul>{v.fase.iter().map(|t| view! { <li>{t.clone()}</li> }).collect::<Vec<_>>()}</ul>
        }
        .into_any(),
        _ => ().into_any(),
    };
    let atalhos = move || match dados.get() {
        Some(Ok(v)) if !v.atalhos.is_empty() => v
            .atalhos
            .iter()
            .map(|a| {
                let url = format!("https://sed.educacao.sp.gov.br{}", a.caminho);
                view! { <button class="chip" on:click=move |_| abrir_portal("Sed", Some(url.clone()), set_aviso)>{a.rotulo.clone()}</button>" " }
            })
            .collect::<Vec<_>>()
            .into_any(),
        Some(Err(e)) => view! { <p class="erro">{e}</p> }.into_any(),
        _ => ().into_any(),
    };
    view! {
        <article class="item" id="cartao-atribuicao">
            <header><h3>"Atribuição de aulas"</h3></header>
            <ul>
                <li><strong>"Durante o ano (atribuição online): "</strong>"pela SED, quando há aulas livres ou substituição; "
                    "o cronograma é da sua Unidade Regional de Ensino."</li>
                <li><strong>"Processo anual: "</strong>"confirmação de participação e conferência de dados pela SED "
                    "(Início > Atribuição Inicial do ano > Conferência de Dados). Dado que você não consegue mudar: peça por "
                    "escrito à escola de classificação."</li>
                <li><strong>"Cadastro emergencial: "</strong>"edital de cada Unidade Regional; os abertos aparecem em "
                    "Oportunidades."</li>
                <li><strong>"Sistema novo: "</strong>"fala-se de um sistema que substituiria a SED na atribuição; ainda sem "
                    "publicação oficial. Quando sair no Diário Oficial, o Ordoc passa a abri-lo aqui."</li>
            </ul>
            <p class="meta">"Prazos e regras saem no Diário Oficial (resoluções e portarias da SEDUC): confira lá antes de cada fase."</p>
            {fase}
            <div>{atalhos}</div>
            <button class="botao" on:click=procurar disabled=move || lendo.get()>
                {move || if lendo.get() { "Procurando…" } else { "Procurar na SED" }}
            </button>
            " "
            <button class="chip" on:click=move |_| abrir_portal("Sed", None, set_aviso)>"Abrir a SED"</button>
            " "
            <button class="chip" on:click=move |_| abrir_portal("DiarioOficial", None, set_aviso)>"Diário Oficial"</button>
            " "
            {atalho(Tela::Oportunidades, "Oportunidades", "cadastro emergencial, seleções e concursos")}
            <p class="meta">{move || situacao.get()}</p>
            <p class="erro">{move || aviso.get()}</p>
        </article>
    }
}

/// Um sistema que o Ordoc abre mas ainda não lê: para que serve, o que o professor faz lá e o que o Ordoc já faz.
struct Guia {
    id: &'static str,
    nome: &'static str,
    serve: &'static str,
    faca: &'static [&'static str],
    ordoc: &'static str,
}

const GUIAS: [Guia; 5] = [
    Guia {
        id: "DiarioOficial",
        nome: "Diário Oficial",
        serve: "Onde saem as publicações oficiais: atribuição, designação, licenças, evolução e resultados de processos.",
        faca: &[
            "Procure o seu nome ou RG para conferir o que foi publicado sobre você.",
            "Confira as datas da atribuição e do cadastro emergencial nas resoluções e portarias da SEDUC.",
        ],
        ordoc: "O Ordoc abre o site aqui dentro. Ainda não procura por você (no plano: busca só quando você tocar).",
    },
    Guia {
        id: "Atendimento",
        nome: "Atendimento SEDUC",
        serve: "Canal oficial de chamados da Secretaria.",
        faca: &[
            "Abra chamado quando um dado da SED ou do SOU SP estiver errado e a escola não conseguir corrigir.",
            "Acompanhe a resposta pelo número do protocolo.",
        ],
        ordoc: "O Ordoc abre o site. Os chamados daqui ainda não são lidos (os do Fala.SP já são).",
    },
    Guia {
        id: "Portalnet",
        nome: "Portalnet (GDAE)",
        serve: "O sistema antigo de cadastros (GDAE): concluintes, vida escolar e registros de antes da SED.",
        faca: &[
            "Consulte um cadastro antigo quando a SED mostrar algo herdado errado.",
            "Para corrigir, peça à escola ou abra chamado no Atendimento SEDUC.",
        ],
        ordoc: "O Ordoc abre o site com o login próprio dele (não é o gov.br).",
    },
    Guia {
        id: "EscolaTotal",
        nome: "Escola Total (Super BI)",
        serve: "O \"Super BI\" da SEDUC (BI Educação SP): painéis de frequência, notas e uso das plataformas da escola e das turmas, com o mesmo login da SED.",
        faca: &[
            "Veja os indicadores das suas turmas antes do conselho e do planejamento.",
            "A frequência costuma atualizar todo dia; o uso das plataformas, uma vez por semana.",
            "A escola acompanha por ele a sua participação semanal no Planejamento de Aula (EFAPE).",
        ],
        ordoc: "O Ordoc abre o site. Os painéis ainda não são lidos (no plano: só contagens das suas turmas, no aparelho).",
    },
    Guia {
        id: "Intranet",
        nome: "Intranet SEDUC",
        serve: "Comunicados, documentos e serviços internos da Secretaria.",
        faca: &["Consulte comunicados e documentos internos quando a escola ou a URE indicar."],
        ordoc: "O Ordoc abre o site aqui dentro.",
    },
];

/// A busca dos portais: cada palavra digitada aparece em algum dos textos, sem acento e sem diferença de maiúscula.
/// Busca vazia mostra tudo.
fn combina(busca: &str, textos: &[&str]) -> bool {
    fn normal(t: &str) -> String {
        t.to_lowercase()
            .chars()
            .map(|c| match c {
                'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
                'é' | 'è' | 'ê' | 'ë' => 'e',
                'í' | 'ì' | 'î' | 'ï' => 'i',
                'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
                'ú' | 'ù' | 'û' | 'ü' => 'u',
                'ç' => 'c',
                _ => c,
            })
            .collect()
    }
    let alvo = normal(&textos.join(" "));
    normal(busca).split_whitespace().all(|p| alvo.contains(p))
}

/// Pedido de 24/11/2026: todo portal que o Ordoc abre tem também a sua parte dentro do Ordoc.
#[component]
fn TelaOutrosSistemas() -> impl IntoView {
    let estados = expect_context::<EstadosPortais>();
    let (aviso, set_aviso) = signal(String::new());
    let cartoes = GUIAS
        .iter()
        .map(|g| {
            let id = g.id;
            view! {
                <article class="item">
                    <header>
                        <h3>{g.nome}</h3>
                        {move || estados.de(id).map(|(cor, texto)| view! { <span class=format!("login {cor}")>{texto}</span> })}
                    </header>
                    <p>{g.serve}</p>
                    <ul>{g.faca.iter().map(|i| view! { <li>{*i}</li> }).collect::<Vec<_>>()}</ul>
                    <p class="meta">{g.ordoc}</p>
                    <button class="botao" on:click=move |_| abrir_portal(id, None, set_aviso)>{format!("Abrir {}", g.nome)}</button>
                </article>
            }
        })
        .collect::<Vec<_>>();
    view! {
        <p class="explica">"Sistemas oficiais que o Ordoc já abre aqui dentro, com o que cada um serve e o que fazer lá."</p>
        <p class="erro">{move || aviso.get()}</p>
        <div class="lista grade-cards">{cartoes}</div>
    }
}

#[component]
fn TelaOutlook() -> impl IntoView {
    view! {
        <ReunioesTeams/>
        <CaixaOutlook/>
    }
}

/// Reuniões da semana do calendário do Outlook, com "Entrar na reunião" no app oficial do Teams (24/11/2026: o Teams
/// não roda dentro do app; o oficial tem picture-in-picture e é leve).
#[component]
fn ReunioesTeams() -> impl IntoView {
    let (dados, set_dados) = signal::<Option<Result<VisaoReunioes, String>>>(None);
    let recarregar = move || {
        spawn_local(async move { set_dados.set(Some(chamar::<VisaoReunioes>("reunioes", Nada {}).await)) });
    };
    recarregar();
    let fundo = expect_context::<tarefas::Tarefas>();
    let atualizando = fundo.rodando(&["atualizar_reunioes"]);
    let (situacao, set_situacao) = signal(String::new());
    let atualizar = move |_| {
        set_situacao.set(tarefas::EM_FUNDO.to_owned());
        fundo.rodar::<String>("Reuniões", "Lendo o calendário da semana no Outlook…", Tela::Outlook, "atualizar_reunioes", String::clone, move |r| match r {
            Ok(m) => {
                set_situacao.set(m);
                recarregar();
            }
            Err(e) => set_situacao.set(e),
        });
    };
    let entrar = move |link: String| {
        #[derive(Serialize)]
        struct Link {
            link: String,
        }
        set_situacao.set("Abrindo o Teams…".to_owned());
        spawn_local(async move {
            match chamar::<String>("entrar_reuniao", Link { link }).await {
                Ok(m) | Err(m) => set_situacao.set(m),
            }
        });
    };
    let corpo = move || match dados.get() {
        Some(Ok(v)) => {
            let itens = v
                .reunioes
                .iter()
                .map(|r| {
                    let link = r.link.clone();
                    let rotulo = if r.link.is_empty() { "Abrir o Teams" } else { "Entrar na reunião" };
                    view! {
                        <li>
                            <span class="hora-reuniao">{r.quando.clone()}</span>" " {r.titulo.clone()}
                            {r.teams.then(|| view! {
                                " " <button class="chip" on:click=move |_| entrar(link.clone())>{rotulo}</button>
                            })}
                        </li>
                    }
                })
                .collect::<Vec<_>>();
            view! {
                {aviso_fonte(v.fonte)}
                {if itens.is_empty() {
                    view! { <p class="meta">"Nenhuma reunião no calendário desta semana."</p> }.into_any()
                } else {
                    view! { <ul>{itens}</ul> }.into_any()
                }}
            }
            .into_any()
        }
        Some(Err(e)) => view! { <p class="erro">{e}</p> }.into_any(),
        None => ().into_any(),
    };
    view! {
        <article class="item">
            <header>
                <h3>"Reuniões da semana (Teams)"</h3>
                <button class="botao" on:click=atualizar disabled=move || atualizando.get()>
                    {move || if atualizando.get() { "Lendo…" } else { "Ler o calendário" }}
                </button>
            </header>
            {corpo}
            <p class="meta">{move || situacao.get()}</p>
            <p class="meta">"Lê o calendário do Outlook @professor; não responde convite. A reunião abre no app do Teams "
                "(com picture-in-picture); sem o link, o botão abre o Teams na agenda dele."</p>
            <button class="chip" on:click=move |_| entrar(String::new())>"Abrir o Teams"</button>
        </article>
    }
}

#[component]
fn TelaOneDrive() -> impl IntoView {
    view! {
        <CartaoDocumentacao/>
        <pei::CartaoPei/>
    }
}

#[component]
fn TelaSouSp() -> impl IntoView {
    view! {
        <p class="explica">"O login do SOU SP (gov.br) já funciona aqui dentro: \"Entrar em SOU SP\" faz o login e volta; para navegar no site, use Portais."</p>
        <CartaoContracheques/>
        {ainda_nao(&[
            "Aulas pagas x aulas dadas (ler o PDF do contracheque no aparelho, só as linhas de AULAS, sem valores)",
            "Férias e vida funcional",
        ])}
    }
}

#[component]
fn TelaPortais() -> impl IntoView {
    let dados = carregar::<Vec<PortalVisao>>("portais");
    let estados = expect_context::<EstadosPortais>();
    let (aviso, set_aviso) = signal(String::new());
    let (logado, set_logado) = signal(String::new());
    // o login terminou no portal: a tela dele saiu da frente sozinha e o Ordoc avisa aqui
    crate::ponte::ouvir("portal-logado", move |v| {
        let nome = v.as_str().unwrap_or("portal").to_owned();
        set_logado.set(format!("Login feito em {nome}: o Ordoc já pode ler por você."));
    });
    // busca (v2, fase 7): filtra os sites oficiais e os outros sistemas, sem acento e sem diferença de maiúscula
    let busca = RwSignal::new(String::new());
    let grupo = move |lista: &[PortalVisao], perfil: &str| {
        let q = busca.get();
        lista
            .iter()
            .filter(|p| p.perfil == perfil && combina(&q, &[&p.nome, &p.descricao]))
            .map(|p| {
                let id = p.id.clone();
                let id2 = p.id.clone();
                let selo = move || estados.de(&id2);
                view! {
                    <button class="portal" on:click=move |_| abrir_portal(&id, None, set_aviso)>
                        <strong>{p.nome.clone()}</strong>
                        {move || selo().map(|(cor, texto)| view! { <span class=format!("login {cor}")>{texto}</span> })}
                        <span>{p.descricao.clone()}</span>
                    </button>
                }
            })
            .collect::<Vec<_>>()
    };
    view! {
        <p class="explica">
            "O site oficial de cada sistema, aberto aqui dentro, sem instalar o app de cada um. O que o Ordoc já lê "
            "e organiza fica no menu, no sistema de cada um. Um login gov.br serve para os da SED (EP e Diário entram "
            "sozinhos pela Sala do Futuro) e a conta @professor para os da Microsoft. O Ordoc nunca guarda senha."
        </p>
        <EntrarEmTodos/>
        <input class="busca-portais" type="search" placeholder="Buscar sistema (ex.: holerite, diário, BI)…"
            aria-label="Buscar sistema" prop:value=move || busca.get() on:input=move |ev| busca.set(event_target_value(&ev))/>
        <p class="erro">{move || aviso.get()}</p>
        <p class="ok">{move || logado.get()}</p>
        {move || match dados.get() {
            None => view! { <p class="carregando">"Carregando…"</p> }.into_any(),
            Some(Err(e)) => view! { <p class="erro">{e}</p> }.into_any(),
            Some(Ok(lista)) => {
                let sed = grupo(&lista, "sed");
                let ms = grupo(&lista, "microsoft");
                // 27/11/2026: Google Drive e Canva (perfis próprios) não apareciam; as plataformas educacionais também
                let mut outras_contas = grupo(&lista, "google");
                outras_contas.extend(grupo(&lista, "canva"));
                let plat = grupo(&lista, "plataformas");
                // os outros sistemas (Diário Oficial, GDAE, Super BI...) na mesma tela, sem repetir o que já está acima
                let q = busca.get();
                let outros = GUIAS
                    .iter()
                    .filter(|g| !lista.iter().any(|p| p.id == g.id) && combina(&q, &[g.nome, g.serve]))
                    .map(|g| {
                        let id = g.id;
                        view! {
                            <button class="portal" on:click=move |_| abrir_portal(id, None, set_aviso)>
                                <strong>{g.nome}</strong>
                                {move || estados.de(id).map(|(cor, texto)| view! { <span class=format!("login {cor}")>{texto}</span> })}
                                <span>{g.serve}</span>
                            </button>
                        }
                    })
                    .collect::<Vec<_>>();
                let nada = sed.is_empty() && ms.is_empty() && outros.is_empty() && outras_contas.is_empty() && plat.is_empty();
                let (tem_sed, tem_ms, tem_outros) = (!sed.is_empty(), !ms.is_empty(), !outros.is_empty());
                let (tem_oc, tem_plat) = (!outras_contas.is_empty(), !plat.is_empty());
                view! {
                    {tem_sed.then(|| view! { <h2>"Conta da SED / gov.br"</h2> })}
                    <div class="grade">{sed}</div>
                    {tem_ms.then(|| view! { <h2>"Conta Microsoft @professor"</h2> })}
                    <div class="grade">{ms}</div>
                    {tem_plat.then(|| view! { <h2>"Plataformas educacionais (sites)"</h2> })}
                    <div class="grade">{plat}</div>
                    {tem_oc.then(|| view! { <h2>"Google da escola e Canva"</h2> })}
                    <div class="grade">{outras_contas}</div>
                    {tem_outros.then(|| view! { <h2>"Outros sistemas oficiais"</h2> })}
                    <div class="grade">{outros}</div>
                    {nada.then(|| view! { <p class="dica">"Nenhum sistema com esse nome. Tente outra palavra (ex.: SED, Teams, contracheque)."</p> })}
                    // no fim da tela (medida no A12: no topo empurrava os portais para baixo)
                    <PlataformasEducacionais aviso=set_aviso/>
                }
                    .into_any()
            }
        }}
    }
}

// ---------------------------------------------------------------------------------------------
// Casca
// ---------------------------------------------------------------------------------------------

/// Telas que mostram estudante (nome, número, resposta): o registro de uso anota só "toque", nunca o texto.
fn tela_com_aluno(t: Tela) -> bool {
    matches!(t, Tela::PainelAlunos | Tela::RelatorioAluno | Tela::Corrigir | Tela::Notas | Tela::Diario | Tela::Ep)
}

pub(crate) fn nome_da_tela(t: Tela) -> &'static str {
    Tela::MENU.iter().find(|i| i.tela == t).map(|i| i.nome).unwrap_or("Tela")
}

/// Modo desenvolvedor (pedido de 25/11/2026): cada tela aberta com o tempo nela e cada toque com o nome do botão
/// vão para a telemetria local (higienizada no back), que alimenta a IA do Ordoc e a prestação de contas ao Claude.
fn registrar_uso(tela: ReadSignal<Tela>) {
    #[derive(Serialize)]
    struct Args {
        tela: String,
        acao: String,
        ms: u64,
    }
    let enviar = |tela: Tela, acao: String, ms: u64| {
        let a = Args { tela: nome_da_tela(tela).to_owned(), acao, ms };
        spawn_local(async move {
            let _ = chamar::<()>("uso", a).await;
        });
    };
    // tempo em cada tela: ao trocar, manda quanto ficou na anterior
    let anterior = StoredValue::new((Tela::Painel, js_sys::Date::now()));
    Effect::new(move |_| {
        let agora_tela = tela.get();
        let (t0, desde) = anterior.get_value();
        if t0 != agora_tela {
            let ms = (js_sys::Date::now() - desde).max(0.0) as u64;
            enviar(t0, format!("saiu para {}", nome_da_tela(agora_tela)), ms);
            anterior.set_value((agora_tela, js_sys::Date::now()));
        }
    });
    // cada toque: o rótulo curto do botão/tópico (nas telas com aluno, só "toque")
    let h = window_event_listener(leptos::ev::click, move |ev| {
        use wasm_bindgen::JsCast;
        let Some(alvo) = ev.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok()) else { return };
        let Ok(Some(el)) = alvo.closest("button, summary, a") else { return };
        let t = tela.get_untracked();
        let texto: String = el.text_content().unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ");
        let acao = if tela_com_aluno(t) || texto.chars().count() > 50 {
            "toque".to_owned()
        } else {
            format!("toque: {texto}")
        };
        enviar(t, acao, 0);
    });
    std::mem::forget(h);
}

/// O que o botão Voltar do Android faz dentro do Ordoc, na ordem: fecha o que está aberto por cima ("( ? )", Aa, menu),
/// volta à tela anterior e, sem histórico, vai à tela Hoje. Devolve `false` só na tela Hoje sem nada aberto: aí o
/// Android sai do app. Puro, para testar sem navegador.
fn passo_voltar(algo_aberto: bool, historico: &mut Vec<Tela>, atual: Tela) -> Option<Option<Tela>> {
    if algo_aberto {
        return Some(None);
    }
    while let Some(t) = historico.pop() {
        if t != atual {
            return Some(Some(t));
        }
    }
    (atual != Tela::Painel).then_some(Some(Tela::Painel))
}

/// Botão "✍️ Preencher com o Ordoc" da página de formulário (Android, 27/11/2026): a MainActivity chama
/// `window.ordocPreencherFormulario()`; o painel "Univo-Ordoc" aparece ao lado da página e lê as perguntas sozinho.
fn registrar_preencher_formulario(auto: cadastro::AutoLer, modo: cadastro::ModoLateral, visivel: cadastro::PainelVisivel) {
    use wasm_bindgen::{closure::Closure, JsCast, JsValue};
    // a página encolhe (Kotlin) e o painel "Univo-Ordoc" aparece no espaço livre, já lendo as perguntas
    let f = Closure::<dyn FnMut()>::new(move || {
        modo.0.set(true);
        visivel.0.set(true);
        auto.pedido.update(|n| *n += 1);
    });
    if let Some(w) = web_sys::window() {
        let _ = js_sys::Reflect::set(&w, &JsValue::from_str("ordocPreencherFormulario"), f.as_ref().unchecked_ref());
    }
    f.forget();
    // o navegador voltou ao Ordoc ("← Voltar ao Ordoc" ou Voltar do Android): o painel fixo fecha junto
    let fechar = Closure::<dyn FnMut()>::new(move || visivel.0.set(false));
    if let Some(w) = web_sys::window() {
        let _ = js_sys::Reflect::set(&w, &JsValue::from_str("ordocAjudanteFechar"), fechar.as_ref().unchecked_ref());
    }
    fechar.forget();
}

/// Pedido do Univo do celular (`ordoc://pedido`, 26/11/2026): a MainActivity chama `window.ordocPedidoChegou()` e a tela
/// vai para a IA, onde fica a lista "Pedidos do Univo" (nada roda sem o toque). Ao abrir o app por um link, a lista é
/// conferida uma vez no começo.
fn registrar_pedido_univo(set_tela: WriteSignal<Tela>) {
    use wasm_bindgen::{closure::Closure, JsCast, JsValue};
    let f = Closure::<dyn FnMut()>::new(move || set_tela.set(Tela::Ia));
    if let Some(w) = web_sys::window() {
        let _ = js_sys::Reflect::set(&w, &JsValue::from_str("ordocPedidoChegou"), f.as_ref().unchecked_ref());
    }
    f.forget();
    spawn_local(async move {
        if let Ok(p) = chamar::<VisaoPonte>("estado_ponte", Nada {}).await {
            if !p.pedidos.is_empty() {
                set_tela.set(Tela::Ia);
            }
        }
    });
}

/// "Compartilhar > Ordoc" (27/11/2026): a MainActivity chama `window.ordocLinkCompartilhado()`; o Rust tira o link do
/// texto e a tela vai para Oportunidades, onde "Entender a oportunidade" já começa com ele. App aberto pelo
/// compartilhamento: confere uma vez no começo.
fn registrar_link_compartilhado(set_tela: WriteSignal<Tela>, recebido: link_oportunidade::LinkRecebido) {
    use wasm_bindgen::{closure::Closure, JsCast, JsValue};
    let buscar = move || {
        spawn_local(async move {
            if let Ok(Some(l)) = chamar::<Option<String>>("link_compartilhado", Nada {}).await {
                recebido.0.set(Some(l));
                set_tela.set(Tela::Oportunidades);
            }
        });
    };
    let f = Closure::<dyn FnMut()>::new(buscar);
    if let Some(w) = web_sys::window() {
        let _ = js_sys::Reflect::set(&w, &JsValue::from_str("ordocLinkCompartilhado"), f.as_ref().unchecked_ref());
    }
    f.forget();
    buscar();
}

/// Guarda o histórico de telas e expõe `window.ordocVoltar()` para o Voltar do Android (MainActivity).
fn registrar_voltar(tela: ReadSignal<Tela>, set_tela: WriteSignal<Tela>, menu_aberto: RwSignal<bool>) {
    use wasm_bindgen::{closure::Closure, JsCast, JsValue};
    const LIMITE: usize = 30;
    let historico = StoredValue::new(Vec::<Tela>::new());
    let voltando = StoredValue::new(false);
    let anterior = StoredValue::new(tela.get_untracked());
    Effect::new(move |_| {
        let agora = tela.get();
        let antes = anterior.get_value();
        if agora == antes {
            return;
        }
        anterior.set_value(agora);
        if voltando.get_value() {
            voltando.set_value(false);
            return;
        }
        historico.update_value(|h| {
            h.push(antes);
            if h.len() > LIMITE {
                h.remove(0);
            }
        });
    });
    let f = Closure::<dyn FnMut() -> bool>::new(move || {
        // o que estiver aberto por cima: o primeiro botão com aria-expanded="true" fecha ao ser tocado
        let aberto = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.query_selector("[aria-expanded=\"true\"]").ok().flatten());
        if let Some(el) = &aberto {
            if let Ok(click) = js_sys::Reflect::get(el, &JsValue::from_str("click")) {
                if let Some(func) = click.dyn_ref::<js_sys::Function>() {
                    let _ = func.call0(el);
                }
            }
        }
        let algo_aberto = aberto.is_some() || menu_aberto.get_untracked();
        menu_aberto.set(false);
        let mut h = historico.get_value();
        let passo = passo_voltar(algo_aberto, &mut h, tela.get_untracked());
        historico.set_value(h);
        match passo {
            Some(Some(t)) => {
                voltando.set_value(true);
                set_tela.set(t);
                true
            }
            Some(None) => true,
            None => false,
        }
    });
    if let Some(w) = web_sys::window() {
        let _ = js_sys::Reflect::set(&w, &JsValue::from_str("ordocVoltar"), f.as_ref().unchecked_ref());
    }
    f.forget();
}

#[component]
fn App() -> impl IntoView {
    let (tela, set_tela) = signal(Tela::Painel);
    provide_context(set_tela);
    registrar_uso(tela);
    // tarefas em segundo plano e o estado do Diário moram aqui: sobrevivem à troca de tela
    provide_context(tarefas::Tarefas::nova());
    provide_context(diario::EstadoDiario::novo());
    let estados = EstadosPortais::novo();
    provide_context(estados);
    provide_context(pilares::PedidoIa(RwSignal::new(String::new())));
    provide_context(pilares::AcaoPedida(RwSignal::new(None)));
    let auto_ler = cadastro::AutoLer { pedido: RwSignal::new(0), feito: RwSignal::new(0) };
    provide_context(auto_ler);
    let modo_lateral = cadastro::ModoLateral(RwSignal::new(false));
    provide_context(modo_lateral);
    let painel_visivel = cadastro::PainelVisivel(RwSignal::new(true));
    provide_context(painel_visivel);
    provide_context(canva::PedidoCanva(RwSignal::new(String::new()), RwSignal::new(None)));
    // celular: o menu fica recolhido atrás do botão "☰" e fecha ao escolher a tela
    let menu_aberto = RwSignal::new(false);
    registrar_voltar(tela, set_tela, menu_aberto);
    registrar_pedido_univo(set_tela);
    let link_recebido = link_oportunidade::LinkRecebido(RwSignal::new(None));
    provide_context(link_recebido);
    registrar_link_compartilhado(set_tela, link_recebido);
    registrar_preencher_formulario(auto_ler, modo_lateral, painel_visivel);
    let segurar_logo = StoredValue::new(None::<TimeoutHandle>);
    let soltar_logo = move || {
        if let Some(h) = segurar_logo.get_value() {
            h.clear();
        }
        segurar_logo.set_value(None);
    };
    let (tema, set_tema) = signal(ponte::tema_salvo());
    ponte::aplicar_tema(&tema.get_untracked());
    ponte::aplicar_fonte(ponte::fonte_salva());
    let trocar_tema = move |_| {
        let novo = match tema.get_untracked().as_str() {
            "auto" => "escuro",
            "escuro" => "claro",
            "claro" => "alto-contraste",
            _ => "auto",
        };
        ponte::aplicar_tema(novo);
        set_tema.set(novo.to_owned());
    };
    // escolher outra tela fecha o menu do celular (o menu agora são os 5 pilares)
    Effect::new(move |_| {
        tela.track();
        menu_aberto.set(false);
    });
    let titulo = move || Tela::MENU.iter().find(|i| i.tela == tela.get()).map(|i| i.nome).unwrap_or_default();
    let dica = move || Tela::MENU.iter().find(|i| i.tela == tela.get()).map(|i| format!(" · {}", i.dica)).unwrap_or_default();
    view! {
        <div class="casca">
            <nav class="lateral" class:aberta=move || menu_aberto.get()>
                // toque longo no logo (0,7 s) abre o Modo técnico (v2); o cartão em Portais e Ajustes faz o mesmo
                <div class="marca" title="Segure o logo para abrir o Modo técnico"
                    on:pointerdown=move |_| {
                        let h = set_timeout_with_handle(move || set_tela.set(Tela::Revisar), std::time::Duration::from_millis(700)).ok();
                        segurar_logo.set_value(h);
                    }
                    on:pointerup=move |_| soltar_logo()
                    on:pointerleave=move |_| soltar_logo()
                    on:pointercancel=move |_| soltar_logo()
                    on:contextmenu=move |ev| ev.prevent_default()>
                    <img src="icone.svg" alt="" width="32" height="32" draggable="false" />
                    <span>"Ordoc"</span>
                    <button class="menu-botao" on:click=move |_| menu_aberto.update(|v| *v = !*v)>
                        {move || if menu_aberto.get() { "✕ Fechar" } else { "☰ Menu" }}
                    </button>
                </div>
                <div class="menu-itens"><pilares::MenuPilares tela=tela set_tela=set_tela/></div>
                <button class="tema" on:click=trocar_tema>
                    {move || format!("Tema: {}", tema.get())}
                </button>
            </nav>
            <main class="conteudo">
                // layout da Sala do Futuro no app todo (pedido de 25/11/2026): o título e o login dos sistemas da
                // tela numa faixa azul, como a faixa da Sala do Futuro; o conteúdo começa logo abaixo
                <pilares::BarraCima tela=tela set_tela=set_tela/>
                <cadastro::PainelLateral/>
                <header class="faixa-tela">
                    <h1>{titulo}<span class="dica">{dica}</span></h1>
                    {move || {
                        let p = tela.get().portais();
                        (!p.is_empty()).then(|| view! { <SeloSistema portais=p/> })
                    }}
                </header>
                <pilares::Abas tela=tela set_tela=set_tela/>
                <tarefas::FaixaTarefas />
                <fila::FaixaFila />

                {move || match tela.get() {
                    Tela::Painel => view! { <TelaPainel /> }.into_any(),
                    Tela::Pedidos => view! { <TelaPedidos /> }.into_any(),
                    Tela::Ia => view! { <TelaIa ir_para=set_tela /> }.into_any(),
                    Tela::Efape => view! { <TelaEfape /> }.into_any(),
                    Tela::Portais => view! { <TelaPortais /> }.into_any(),
                    Tela::Ep => view! { <TelaEp/> }.into_any(),
                    Tela::Corrigir => view! { <correcao::TelaCorrecao/> }.into_any(),
                    Tela::Diario => view! { <diario::TelaDiario/> }.into_any(),
                    Tela::Oportunidades => view! { <TelaOportunidades/> }.into_any(),
                    Tela::PainelAlunos => view! { <TelaPainelAlunos/> }.into_any(),
                    Tela::RelatorioAluno => view! { <relatorio::TelaRelatorio/> }.into_any(),
                    Tela::Notas => view! { <notas::TelaNotas/> }.into_any(),
                    Tela::Revisar => view! { <TelaRevisar/> }.into_any(),
                    Tela::Sed => view! { <TelaSed/> }.into_any(),
                    Tela::SalaDoFuturo => view! { <sala_futuro::TelaSalaDoFuturo/> }.into_any(),
                    Tela::Outlook => view! { <TelaOutlook/> }.into_any(),
                    Tela::OneDrive => view! { <TelaOneDrive/> }.into_any(),
                    Tela::SouSp => view! { <TelaSouSp/> }.into_any(),
                    Tela::OutrosSistemas => view! { <TelaOutrosSistemas/> }.into_any(),
                    Tela::Planos => view! { <planos::TelaPlanos/> }.into_any(),
                    Tela::Canva => view! { <canva::TelaCanva/> }.into_any(),
                    Tela::Ias => view! { <pilares::TelaIas/> }.into_any(),
                    Tela::PilarAulas => view! { <pilares::TelaPilar pilar=pilares::Pilar::Aulas/> }.into_any(),
                    Tela::PilarAlunos => view! { <pilares::TelaPilar pilar=pilares::Pilar::Alunos/> }.into_any(),
                    Tela::PilarCarreira => view! { <pilares::TelaPilar pilar=pilares::Pilar::Carreira/> }.into_any(),
                    Tela::PilarPortais => view! { <pilares::TelaPilar pilar=pilares::Pilar::Portais/> }.into_any(),
                }}
            </main>
        </div>
    }
}

fn main() {
    console_error_panic_hook::set_once();
    mount_to_body(App);
}

#[cfg(test)]
mod testes_voltar {
    use super::*;

    #[test]
    fn voltar_fecha_o_aberto_depois_volta_de_tela_e_so_sai_na_tela_hoje() {
        let mut h = vec![Tela::Painel, Tela::Diario];
        // algo aberto por cima: só fecha, não mexe no histórico
        assert_eq!(passo_voltar(true, &mut h, Tela::Pedidos), Some(None));
        assert_eq!(h.len(), 2);
        assert_eq!(passo_voltar(false, &mut h, Tela::Pedidos), Some(Some(Tela::Diario)));
        assert_eq!(passo_voltar(false, &mut h, Tela::Diario), Some(Some(Tela::Painel)));
        // na tela Hoje sem histórico: o Android sai do app
        assert_eq!(passo_voltar(false, &mut h, Tela::Painel), None);
        // sem histórico fora da tela Hoje: vai para Hoje
        assert_eq!(passo_voltar(false, &mut Vec::new(), Tela::Diario), Some(Some(Tela::Painel)));
        // a própria tela no histórico é pulada
        assert_eq!(passo_voltar(false, &mut vec![Tela::Diario], Tela::Diario), Some(Some(Tela::Painel)));
    }

    #[test]
    fn cada_sistema_do_painel_leva_a_tela_que_resolve() {
        assert_eq!(tela_do_sistema("Diário (Sala do Futuro)"), Some(Tela::Diario));
        assert_eq!(tela_do_sistema("SED / Professor Presente"), Some(Tela::Sed));
        assert_eq!(tela_do_sistema("Fala SP"), Some(Tela::Pedidos));
        assert_eq!(tela_do_sistema("Tarefa SP"), Some(Tela::Corrigir));
        assert_eq!(tela_do_sistema("Direção da escola"), None, "canal sem tela: sem botão");
    }

    #[test]
    fn busca_dos_portais_ignora_acento_e_maiuscula() {
        assert!(combina("", &["SED"]), "busca vazia mostra tudo");
        assert!(combina("diario", &["Diário de Classe", ""]));
        assert!(combina("SUPER bi", &["Escola Total (Super BI)", "painéis"]));
        assert!(combina("holerite", &["SOU SP", "Holerite, férias e vida funcional"]));
        assert!(!combina("teams", &["SED", "Secretaria Escolar Digital"]));
    }

    #[test]
    fn resumo_do_diagnostico_em_linguagem_simples() {
        assert_eq!(resumo_diagnostico(0, 0, 7).0, "neutro");
        assert_eq!(resumo_diagnostico(50, 0, 7).0, "verde");
        assert_eq!(resumo_diagnostico(50, 5, 7).0, "amarelo", "até 10% com erro");
        assert_eq!(resumo_diagnostico(50, 6, 7).0, "vermelho");
    }
}

#[derive(Clone, Debug, Deserialize)]
struct VisaoPlataforma {
    nome: String,
    portal: String,
    para: String,
    motivo: String,
}

/// Plataformas educacionais da SEDUC separadas pelas disciplinas das aulas do professor (27/11/2026): "Para as suas
/// aulas" primeiro; as outras continuam acessíveis (como na Sala do Futuro), recolhidas.
#[component]
fn PlataformasEducacionais(aviso: WriteSignal<String>) -> impl IntoView {
    let dados = carregar::<(bool, Vec<VisaoPlataforma>)>("plataformas_educacionais");
    let botao = move |p: VisaoPlataforma| {
        let portal = p.portal.clone();
        let detalhe = if p.motivo.is_empty() { p.para.clone() } else { format!("{} · pela sua aula de {}", p.para, p.motivo.to_lowercase()) };
        view! {
            <button class="portal" on:click=move |_| abrir_portal(&portal, None, aviso)>
                <strong>{p.nome.clone()}</strong>
                <span>{detalhe}</span>
            </button>
        }
    };
    move || match dados.get() {
        Some(Ok((tem_aulas, lista))) => {
            let (suas, outras): (Vec<_>, Vec<_>) = lista.into_iter().partition(|p| !p.motivo.is_empty());
            let n_outras = outras.len();
            Some(view! {
                <section class="plataformas" aria-label="Plataformas educacionais">
                    <h2>"Plataformas educacionais"</h2>
                    {(!tem_aulas).then(|| view! {
                        <p class="dica">"Abra o Diário uma vez: com as disciplinas das suas aulas o Ordoc separa as plataformas que você usa."</p>
                    })}
                    {(!suas.is_empty()).then(|| view! {
                        <h3>"Para as suas aulas"</h3>
                        <div class="grade">{suas.into_iter().map(botao).collect::<Vec<_>>()}</div>
                    })}
                    <details class="topico">
                        <summary><span class="topico-nome">{format!("Outras plataformas ({n_outras})")}</span>
                            <span class="meta">"não são das suas aulas, mas pode abrir"</span></summary>
                        <div class="grade">{outras.into_iter().map(botao).collect::<Vec<_>>()}</div>
                    </details>
                </section>
            })
        }
        _ => None,
    }
}
