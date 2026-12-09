//! Tela "Corrigir" no jeito da correção da Sala do Futuro, mais simples (pedido do Rafael, 21/11/2026):
//! 1. cartões das tarefas (Tarefa SP e EP juntas) com quantos envios faltam e quantos já têm nota;
//! 2. a tarefa aberta mostra UM envio por vez ("Envio 3 de 12"): resposta, notas de 1 a 10 num toque, "Usar a
//!    sugestão da IA", comentários prontos e Anterior/Próximo;
//! 3. a barra de baixo lança as notas da tarefa: ensaio na plataforma e o "sim" do professor (nunca nota 0).
//! A resposta do estudante só existe na memória do app enquanto esta tela está aberta (ao sair, o back esquece).

use std::collections::{BTreeMap, HashMap};

use leptos::prelude::*;
use leptos::task::spawn_local;
use ordoc_core::visao::{ItemCorrecaoVisao, NotaDecidida, PreparoLancamento, SugestaoVisao, VisaoCorrecao, VisaoEp};
use serde::Serialize;

use crate::ponte::chamar;

#[derive(Serialize)]
struct Nada {}

/// Nota e comentário que o professor vai lançar (nota 0 = ainda não decidiu).
#[derive(Clone, Default, PartialEq)]
struct Decisao {
    nota: u8,
    comentario: String,
    incluir: bool,
}

fn rotulo_motivo(m: &str) -> &'static str {
    match m {
        "aguarda_professor" => "aguarda você",
        "zero_da_ia" => "a IA da plataforma deu 0",
        "nota_zero_professor" => "nota 0 lançada (o critério é mínimo 1)",
        "reaberto_sem_reenvio" => "reaberto e não reenviado: nota mínima 1",
        "ja_avaliado" => "já avaliado",
        _ => "para corrigir",
    }
}

#[component]
pub fn TelaCorrecao() -> impl IntoView {
    let itens = RwSignal::new(Vec::<ItemCorrecaoVisao>::new());
    let ia_local = RwSignal::new(false);
    let situacao = RwSignal::new(String::new());
    let lendo = RwSignal::new(false);
    // tarefa aberta (None = cartões das tarefas) e o envio mostrado dentro dela
    let tarefa_aberta = RwSignal::new(None::<u64>);
    let pos = RwSignal::new(0usize);
    let sugestoes = RwSignal::new(HashMap::<u32, SugestaoVisao>::new());
    let pensando = RwSignal::new(None::<u32>);
    let decisoes = RwSignal::new(HashMap::<u32, Decisao>::new());
    let preparo = RwSignal::new(None::<(u64, PreparoLancamento)>);
    // Imagens já abertas (indice, midia) -> data: URL (só memória da tela).
    let imagens = RwSignal::new(HashMap::<(u32, i64), String>::new());
    // Tarefas da EP com envio esperando nota (do ep.json, já lido pelo "Atualizar da EP").
    let tarefas_ep = RwSignal::new(Vec::<(u64, String, u32)>::new());
    let carregar_ep = move || {
        spawn_local(async move {
            // Só dados reais: sem o ep.json do professor o back devolve o exemplo, que nunca vira tarefa para corrigir.
            if let Ok(v) = chamar::<VisaoEp>("ep", Nada {}).await.map_err(|_| ()).and_then(|v| if v.fonte.starts_with("seus dados") { Ok(v) } else { Err(()) }) {
                let mut lista: Vec<(u64, String, u32)> = v
                    .tarefas
                    .into_iter()
                    .filter(|t| t.a_avaliar > 0)
                    .filter_map(|t| cmid_do_link(&t.link).map(|c| (c, format!("{} · {}", t.tarefa, t.curso), t.a_avaliar)))
                    .collect();
                // as que têm mais envios esperando primeiro
                lista.sort_by(|a, b| b.2.cmp(&a.2));
                let _ = tarefas_ep.try_set(lista);
            }
        });
    };
    carregar_ep();
    // "Atualizar a EP" aqui mesmo (antes ficava na tela Entregas: 21/11/2026, juntas numa tela só)
    let fundo = expect_context::<crate::tarefas::Tarefas>();
    let lendo_ep = fundo.rodando(&["atualizar_ep"]);
    let atualizar_ep = move |_| {
        fundo.rodar::<String>("Plataforma EP", "Lendo as tarefas da EP (uma por vez, com calma)…", crate::Tela::Corrigir, "atualizar_ep", String::clone, move |r| {
            if let Err(e) = r {
                let _ = situacao.try_set(e);
            }
            carregar_ep();
        });
    };
    let abrir_ep = move |cmid: u64| {
        #[derive(Serialize)]
        struct Args {
            cmid: u64,
        }
        lendo.set(true);
        situacao.set("Lendo os envios desta tarefa da EP (o app entra sozinho; pode levar um minuto)…".into());
        spawn_local(async move {
            match chamar::<VisaoCorrecao>("correcao_ep_coletar", Args { cmid }).await {
                Ok(v) => {
                    let mut msg = format!("{} envio(s) esperando nota nesta tarefa.", v.itens.len());
                    for a in &v.avisos {
                        msg.push(' ');
                        msg.push_str(a);
                    }
                    situacao.set(msg);
                    ia_local.set(v.ia_local);
                    sugestoes.set(HashMap::new());
                    decisoes.set(HashMap::new());
                    imagens.set(HashMap::new());
                    preparo.set(None);
                    tarefa_aberta.set(v.itens.first().map(|i| i.tarefa_id));
                    itens.set(v.itens);
                    pos.set(0);
                }
                Err(e) => situacao.set(e),
            }
            lendo.set(false);
        });
    };
    let ver_imagem = move |indice: u32, midia: i64| {
        #[derive(Serialize)]
        struct Args {
            indice: u32,
            midia: i64,
        }
        spawn_local(async move {
            match chamar::<String>("correcao_midia", Args { indice, midia }).await {
                Ok(url) => imagens.update(|m| {
                    m.insert((indice, midia), url);
                }),
                Err(e) => situacao.set(e),
            }
        });
    };
    let abrir_avaliador = move |url: String| {
        #[derive(Serialize)]
        struct Args {
            portal: String,
            url: Option<String>,
        }
        spawn_local(async move {
            if let Err(e) = chamar::<()>("abrir_portal", Args { portal: "EducacaoProfissional".into(), url: Some(url) }).await {
                situacao.set(e);
            }
        });
    };
    let enviando = RwSignal::new(false);

    // ao sair da tela, a resposta dos estudantes sai da memória do app
    on_cleanup(move || {
        spawn_local(async move {
            let _ = chamar::<()>("correcao_fechar", Nada {}).await;
        })
    });

    let ler = move |_| {
        lendo.set(true);
        situacao.set("Lendo o Tarefa SP pela Sala do Futuro (o app entra sozinho; se pedir login, entre e toque de novo)…".into());
        spawn_local(async move {
            match chamar::<VisaoCorrecao>("correcao_coletar", Nada {}).await {
                Ok(v) => {
                    situacao.set(format!(
                        "{} envio(s) para corrigir em {} tarefa(s) lida(s); {} já finalizado(s) por você.",
                        v.itens.len(),
                        v.tarefas_lidas,
                        v.ja_finalizadas
                    ));
                    ia_local.set(v.ia_local);
                    itens.set(v.itens);
                    sugestoes.set(HashMap::new());
                    decisoes.set(HashMap::new());
                    preparo.set(None);
                    tarefa_aberta.set(None);
                    pos.set(0);
                }
                Err(e) => situacao.set(e),
            }
            lendo.set(false);
        });
    };

    let sugerir = move |indice: u32, revisar: bool| {
        #[derive(Serialize)]
        struct Args {
            indice: u32,
            revisar: bool,
        }
        pensando.set(Some(indice));
        spawn_local(async move {
            match chamar::<SugestaoVisao>("correcao_sugerir", Args { indice, revisar }).await {
                Ok(s) => {
                    decisoes.update(|d| {
                        d.insert(
                            indice,
                            Decisao { nota: s.nota, comentario: s.comentario.clone(), incluir: s.decisao == "Lancar" },
                        );
                    });
                    sugestoes.update(|m| {
                        m.insert(indice, s);
                    });
                }
                Err(e) => situacao.set(e),
            }
            pensando.set(None);
        });
    };

    let preparar = move |tarefa_id: u64| {
        #[derive(Serialize)]
        struct Args {
            notas: Vec<NotaDecidida>,
        }
        let do_tarefa: Vec<u32> =
            itens.with(|v| v.iter().filter(|i| i.tarefa_id == tarefa_id).map(|i| i.indice).collect());
        let notas: Vec<NotaDecidida> = decisoes.with(|d| {
            do_tarefa
                .iter()
                .filter_map(|i| d.get(i).filter(|x| x.incluir && (1..=10).contains(&x.nota)).map(|x| (i, x)))
                .map(|(i, x)| NotaDecidida { indice: *i, nota: x.nota, comentario: x.comentario.clone() })
                .collect()
        });
        if notas.is_empty() {
            situacao.set("Marque \"lançar\" em pelo menos um envio desta tarefa (nota de 1 a 10).".into());
            return;
        }
        enviando.set(true);
        situacao.set("Conferindo o lote na plataforma (ensaio, nada é gravado)…".into());
        spawn_local(async move {
            match chamar::<PreparoLancamento>("correcao_preparar", Args { notas }).await {
                Ok(p) => {
                    situacao.set(String::new());
                    preparo.set(Some((tarefa_id, p)));
                }
                Err(e) => situacao.set(e),
            }
            enviando.set(false);
        });
    };

    let confirmar = move |_| {
        #[derive(Serialize)]
        struct Args {
            chave: String,
        }
        let Some((_, p)) = preparo.get_untracked() else { return };
        preparo.set(None);
        enviando.set(true);
        situacao.set("Lançando…".into());
        spawn_local(async move {
            match chamar::<(String, Vec<u32>)>("correcao_confirmar", Args { chave: p.chave }).await {
                Ok((msg, feitos)) => {
                    situacao.set(msg);
                    itens.update(|v| v.retain(|i| !feitos.contains(&i.indice)));
                    // a tarefa ficou sem envio: volta aos cartões; senão, o primeiro que sobrou
                    let resta = tarefa_aberta.get_untracked().is_some_and(|t| itens.with_untracked(|v| v.iter().any(|i| i.tarefa_id == t)));
                    if !resta {
                        tarefa_aberta.set(None);
                    }
                    pos.set(0);
                    // se o lote foi para a fila offline, a faixa "Envios guardados" aparece já
                    crate::fila::avisar();
                }
                Err(e) => situacao.set(e),
            }
            enviando.set(false);
        });
    };

    let detalhe = move |it: ItemCorrecaoVisao| {
        let i = it.indice;
        let vazia = it.partes.iter().all(|p| p.texto.trim().is_empty() && p.url.is_none());
        let partes = it
            .partes
            .iter()
            .map(|p| {
                let texto = p.texto.clone();
                match (p.tipo.as_str(), p.url.clone()) {
                    ("imagem", Some(u)) if u.starts_with("midia:") => {
                        let k: i64 = u.trim_start_matches("midia:").parse().unwrap_or(-1);
                        view! {
                            <div class="parte-midia">
                                {move || match imagens.with(|m| m.get(&(i, k)).cloned()) {
                                    Some(src) => view! { <img class="imagem-envio" src=src alt="imagem enviada pelo estudante" /> }.into_any(),
                                    None => {
                                        let rotulo = format!("Ver {texto}");
                                        view! { <button class="botao" on:click=move |_| ver_imagem(i, k)>{rotulo}</button> }.into_any()
                                    }
                                }}
                            </div>
                        }
                        .into_any()
                    }
                    (_, Some(u)) if u.starts_with("https://") => view! {
                        <div class="parte-midia">
                            <span class="meta">{texto}</span>
                            " "
                            <button class="botao" on:click=move |_| abrir_avaliador(u.clone())>"Abrir no avaliador"</button>
                        </div>
                    }
                    .into_any(),
                    _ => view! { <div class="resposta-aluno">{texto}</div> }.into_any(),
                }
            })
            .collect::<Vec<_>>();
        let sugestao = move || sugestoes.with(|m| m.get(&i).cloned());
        let decisao = move || decisoes.with(|d| d.get(&i).cloned().unwrap_or_default());
        let mudar = move |f: Box<dyn FnOnce(&mut Decisao)>| {
            decisoes.update(|d| f(d.entry(i).or_default()));
        };
        view! {
            <div class="correcao-detalhe">
                <span class="selo">{rotulo_motivo(&it.motivo)}</span>
                <details>
                    <summary>"Enunciado"</summary>
                    <p class="meta">{it.enunciado.clone()}</p>
                </details>
                <p class="rotulo">"Resposta do estudante"</p>
                {if vazia { view! { <div class="resposta-aluno">"(sem texto)"</div> }.into_any() } else { partes.into_any() }}
                {it.parecer_plataforma.clone().map(|p| view! { <p class="meta">{p}</p> })}
                <div class="acoes">
                    <button
                        class="botao primario"
                        disabled=move || pensando.get().is_some()
                        on:click=move |_| sugerir(i, false)
                    >
                        {move || if pensando.get() == Some(i) { "Avaliando…" } else { "IA ajudar a avaliar" }}
                    </button>
                    {move || sugestao().map(|_| view! {
                        <button
                            class="botao"
                            disabled=move || pensando.get().is_some()
                            on:click=move |_| sugerir(i, true)
                        >
                            "Revisar de novo"
                        </button>
                    })}
                </div>
                {move || sugestao().map(|s| {
                    let classe = if s.decisao == "Lancar" { "sugestao" } else { "sugestao atencao" };
                    let (nota_ia, comentario_ia) = (s.nota, s.comentario.clone());
                    let ev = s.evidencias.iter().map(|e| view! { <li><mark>{e.clone()}</mark></li> }).collect::<Vec<_>>();
                    view! {
                        <div class=classe>
                            <p>
                                <strong>{if s.nota == 0 { "Sem nota sugerida".to_owned() } else { format!("Sugestão: {}", s.nota) }}</strong>
                                {if s.novo_envio { " · pedir novo envio" } else { "" }}
                                {format!(" · {}", s.origem)}
                                {(s.revisoes > 0).then(|| format!(" · revisão {}", s.revisoes))}
                            </p>
                            <p class="meta">{s.motivo.clone()}</p>
                            {(!ev.is_empty()).then(|| view! { <ul class="evidencias">{ev}</ul> })}
                            {(nota_ia >= 1).then(|| view! {
                                <button class="botao" on:click=move |_| {
                                    let c = comentario_ia.clone();
                                    mudar(Box::new(move |d| { d.nota = nota_ia; d.comentario = c; d.incluir = true; }));
                                }>{format!("Usar a sugestão (nota {nota_ia})")}</button>
                            })}
                        </div>
                    }
                })}
                <p class="rotulo">"Nota (um toque; nunca 0: o mínimo é 1)"</p>
                <div class="notas-rapidas">
                    {(1..=10u8).map(|n| view! {
                        <button
                            class="nota"
                            class:sel=move || { let d = decisao(); d.incluir && d.nota == n }
                            on:click=move |_| mudar(Box::new(move |d| { d.nota = n; d.incluir = true; }))
                        >{n}</button>
                    }).collect::<Vec<_>>()}
                    {move || decisao().incluir.then(|| view! {
                        <button class="chip" title="tirar a nota deste envio do lançamento" on:click=move |_| mudar(Box::new(|d| d.incluir = false))>"Deixar sem nota"</button>
                    })}
                </div>
                <div class="chips">
                    {COMENTARIOS.iter().map(|c| view! {
                        <button class="chip" on:click=move |_| mudar(Box::new(move |d| d.comentario = (*c).to_owned()))>{*c}</button>
                    }).collect::<Vec<_>>()}
                </div>
                <textarea
                    rows="3"
                    placeholder="Comentário para o estudante (até 2 frases: o que ficou bom e o que faltou)"
                    prop:value=move || decisao().comentario
                    on:input=move |ev| {
                        let t = event_target_value(&ev);
                        mudar(Box::new(move |d| d.comentario = t));
                    }
                ></textarea>
            </div>
        }
    };

    // grupos de envios por tarefa: (tarefa_id, título, envios, com nota)
    let grupos = move || {
        let mut g: BTreeMap<u64, (String, usize, usize)> = BTreeMap::new();
        let d = decisoes.get();
        for it in itens.get() {
            let e = g.entry(it.tarefa_id).or_insert_with(|| (format!("{} · {}", it.tarefa, it.turma), 0, 0));
            e.1 += 1;
            if d.get(&it.indice).is_some_and(|x| x.incluir && (1..=10).contains(&x.nota)) {
                e.2 += 1;
            }
        }
        g
    };
    let da_tarefa = move || {
        tarefa_aberta
            .get()
            .map(|t| itens.with(|v| v.iter().filter(|i| i.tarefa_id == t).cloned().collect::<Vec<_>>()))
            .unwrap_or_default()
    };
    let abrir_tarefa = move |t: u64| {
        tarefa_aberta.set(Some(t));
        pos.set(0);
        preparo.set(None);
    };

    // 1) cartões das tarefas
    let cartoes = move || {
        let tarefas = grupos()
            .into_iter()
            .map(|(t, (titulo, n, k))| view! {
                <button class="cartao-tarefa" on:click=move |_| abrir_tarefa(t)>
                    <span class="selo">"Tarefa SP"</span>
                    <strong>{titulo}</strong>
                    <span class="meta">{format!("{n} para corrigir · {k} com nota")}</span>
                </button>
            })
            .collect::<Vec<_>>();
        let ep = tarefas_ep
            .get()
            .into_iter()
            .map(|(cmid, nome, n)| view! {
                <button class="cartao-tarefa" disabled=move || lendo.get() on:click=move |_| abrir_ep(cmid)>
                    <span class="selo destaque">"EP"</span>
                    <strong>{nome}</strong>
                    <span class="meta">{format!("{n} envio(s) esperando nota")}</span>
                </button>
            })
            .collect::<Vec<_>>();
        let vazio = tarefas.is_empty() && ep.is_empty();
        view! {
            <div class="grade-tarefas">{tarefas}{ep}</div>
            {vazio.then(|| view! { <p class="meta">"Nada para corrigir na lista. Toque em \"Buscar no Tarefa SP\" ou em \"Atualizar a EP\"."</p> })}
        }
    };

    // 2) a tarefa aberta: um envio por vez
    let tarefa = move || {
        let v = da_tarefa();
        let n = v.len();
        let Some(tid) = v.first().map(|i| i.tarefa_id) else {
            return view! { <p class="meta">"Esta tarefa não tem mais envio para corrigir."</p> }.into_any();
        };
        let titulo = v.first().map(|i| format!("{} · {}", i.tarefa, i.turma)).unwrap_or_default();
        let k = grupos().get(&tid).map(|g| g.2).unwrap_or(0);
        let p = pos.get().min(n.saturating_sub(1));
        let atual = v.get(p).cloned();
        view! {
            <div class="barra-tarefa">
                <button class="chip" on:click=move |_| { tarefa_aberta.set(None); preparo.set(None); }>"← Tarefas"</button>
                <strong>{titulo}</strong>
            </div>
            <div class="area">
                <div class="area-topo">
                    <span>{format!("Envio {} de {n}", p + 1)}</span>
                    <span class="mono">{format!("{k} de {n} com nota")}</span>
                </div>
                <div class=format!("barra {}", crate::cor_regua(k as f64 * 100.0 / n.max(1) as f64))>
                    <div class="barra-cheia" style=format!("width:{:.1}%", k as f64 * 100.0 / n.max(1) as f64)></div>
                </div>
            </div>
            {atual.map(detalhe)}
            <div class="navegar-envios">
                <button class="botao" disabled=move || pos.get() == 0 on:click=move |_| pos.update(|x| *x = x.saturating_sub(1))>"◀ Anterior"</button>
                <button class="botao" disabled=move || { pos.get() + 1 >= n } on:click=move |_| pos.update(|x| *x = (*x + 1).min(n.saturating_sub(1)))>"Próximo ▶"</button>
            </div>
            <div class="lancar-fixo">
                {move || preparo.get().map(|(_, p)| view! {
                    <div class="confirmar">
                        <p><strong>{p.pergunta.clone()}</strong></p>
                        <div class="acoes">
                            <button class="botao primario" on:click=confirmar disabled=move || enviando.get()>"Sim, lançar"</button>
                            <button class="botao" on:click=move |_| preparo.set(None)>"Não"</button>
                        </div>
                    </div>
                })}
                <button class="botao primario" disabled=move || enviando.get() || k == 0 on:click=move |_| preparar(tid)>
                    {if k == 0 { "Dê nota a um envio para lançar".to_owned() } else { format!("Lançar {k} nota(s) desta tarefa") }}
                </button>
            </div>
        }
        .into_any()
    };

    view! {
        <div class="tela-correcao">
            // selo de privacidade (v2, fase 4): sempre à vista, também durante a correção
            <p class="selo-privacidade" role="note">
                <span aria-hidden="true">"🔒"</span>
                {move || if ia_local.get() {
                    "IA local ligada: avalia no aparelho, sem mandar a resposta do estudante para fora."
                } else {
                    "Sem o módulo de IA offline: a sugestão vem da rubrica da tarefa e sempre fica para você decidir. A resposta do estudante nunca vai para IA online."
                }}
            </p>
            {move || tarefa_aberta.get().is_none().then(|| view! {
                <div class="chips">
                    <button class="botao primario" on:click=ler disabled=move || lendo.get()>
                        {move || if lendo.get() { "Buscando…" } else { "Buscar no Tarefa SP" }}
                    </button>
                    <button class="botao" on:click=atualizar_ep disabled=move || lendo_ep.get()>
                        {move || if lendo_ep.get() { "Lendo a EP…" } else { "Atualizar a EP" }}
                    </button>
                </div>
            })}
            <p class="situacao">{move || situacao.get()}</p>
            {move || if tarefa_aberta.get().is_some() { tarefa().into_any() } else { cartoes().into_any() }}
        </div>
    }
}

/// Comentários prontos (um toque); o professor edita à vontade.
const COMENTARIOS: [&str; 4] = [
    "Muito bem! Resposta completa.",
    "Bom caminho: faltou explicar o porquê.",
    "Releia o enunciado e envie de novo.",
    "Faltou responder parte da pergunta.",
];

/// `cmid` da tarefa no link do Moodle (`.../mod/assign/view.php?id=123`).
fn cmid_do_link(link: &str) -> Option<u64> {
    let resto = link.split("id=").nth(1)?;
    let n: String = resto.chars().take_while(char::is_ascii_digit).collect();
    n.parse().ok().filter(|c: &u64| *c > 0)
}
