//! Central de documentos (redesign v2, fase 5): 3 toques, tipo → turma → pronto (Word, PDF, planilha, slides ou
//! copiar). Tudo é montado aqui no aparelho, com o que o Ordoc já tem: planos do escopo-sequência oficial
//! (`ordoc_core::planos_apoio`), o relatório da turma em CONTAGENS e o fechamento do bimestre. Nenhum documento daqui
//! leva nome de aluno (o relatório com nomes fica na tela Frequência e risco, atrás do "Mostrar nomes").

use leptos::prelude::*;
use leptos::task::spawn_local;
use ordoc_core::planos_apoio::{aula_eventual, nome_componente, plano_compensacao, plano_recuperacao, COMPONENTES};
use ordoc_core::relatorio_turma::TurmaRelatorio;
use ordoc_core::visao::VisaoEp;
use serde::Serialize;

use crate::pecas::{EstadoEtapa, Etapas};
use crate::ponte::{chamar, copiar};

#[derive(Serialize)]
struct Nada {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TipoDoc {
    Recuperacao,
    Compensacao,
    AulaEventual,
    RelatorioTurma,
    Fechamento,
}

impl TipoDoc {
    const TODOS: [TipoDoc; 5] =
        [TipoDoc::Recuperacao, TipoDoc::Compensacao, TipoDoc::RelatorioTurma, TipoDoc::AulaEventual, TipoDoc::Fechamento];

    fn nome(self) -> &'static str {
        match self {
            TipoDoc::Recuperacao => "Plano de recuperação",
            TipoDoc::Compensacao => "Compensação de ausências",
            TipoDoc::AulaEventual => "Aula de última hora",
            TipoDoc::RelatorioTurma => "Relatório da turma",
            TipoDoc::Fechamento => "Fechamento do bimestre",
        }
    }

    /// Precisa escolher a turma? (aula de última hora e fechamento não.)
    fn pede_turma(self) -> bool {
        matches!(self, TipoDoc::Recuperacao | TipoDoc::Compensacao | TipoDoc::RelatorioTurma)
    }

    /// Usa o componente curricular (os planos e a aula).
    fn pede_componente(self) -> bool {
        matches!(self, TipoDoc::Recuperacao | TipoDoc::Compensacao | TipoDoc::AulaEventual)
    }
}

/// Bimestre provável pelo mês (calendário da SEDUC: fev-abr 1º, mai-jul 2º, ago-set 3º, out-dez 4º). O professor
/// troca na lista se a escola estiver em outra data.
pub fn bimestre_do_mes(mes: u32) -> u32 {
    match mes {
        5..=7 => 2,
        8..=9 => 3,
        10..=12 => 4,
        _ => 1,
    }
}

/// Relatório da turma só com números (vai para a coordenação ou o conselho; nunca leva nome).
pub fn relatorio_turma_texto(t: &TurmaRelatorio) -> String {
    let mut s = format!("# Relatório da turma {}\n", t.turma);
    s.push_str(&format!("- Estudantes na leitura da plataforma: {}\n", t.alunos));
    if t.com_faltas == 0 {
        s.push_str("- Faltas: a leitura não trouxe a frequência; conferir no Diário de Classe\n");
    } else {
        s.push_str(&format!("- Em risco por falta (presença abaixo de 75%): {}\n", t.risco_falta));
        s.push_str(&format!("- Em atenção (faltas entre 20% e 25%): {}\n", t.atencao_falta));
    }
    s.push_str(&format!("- Em risco por nota (atividades abaixo de 5, contando o que falta): {}\n", t.risco_nota));
    s.push_str("# Encaminhamentos\n");
    if t.risco_falta + t.atencao_falta > 0 {
        s.push_str("- Compensação de ausências na forma do regimento, com atividades do bimestre\n");
    }
    if t.risco_nota > 0 {
        s.push_str("- Plano de recuperação contínua e cobrança das atividades pendentes da plataforma\n");
    }
    if t.risco_falta + t.atencao_falta + t.risco_nota == 0 {
        s.push_str("- Turma sem risco na leitura; seguir acompanhando\n");
    }
    s.push_str("# Observação\n- Contagens da plataforma EP lidas no aparelho do professor; a nota e a frequência oficiais são as do Diário de Classe.\n");
    s
}

fn hoje() -> (String, u32) {
    let d = js_sys::Date::new_0();
    let mes = d.get_month() + 1;
    (format!("{:04}-{:02}-{:02}", d.get_full_year(), mes, d.get_date()), mes)
}

fn guardado(chave: &str) -> Option<String> {
    web_sys::window().and_then(|w| w.local_storage().ok().flatten()).and_then(|s| s.get_item(chave).ok().flatten())
}

fn guardar(chave: &str, valor: &str) {
    if let Some(s) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
        let _ = s.set_item(chave, valor);
    }
}

#[component]
pub fn CentralDocumentos() -> impl IntoView {
    let tipo = RwSignal::new(None::<TipoDoc>);
    // turma escolhida: Some("") = sem turma
    let turma = RwSignal::new(None::<String>);
    let componente = RwSignal::new(
        guardado("ordoc.doc.componente").filter(|c| COMPONENTES.contains(&c.as_str())).unwrap_or_else(|| COMPONENTES[0].to_owned()),
    );
    let (data_hoje, mes) = hoje();
    let bimestre = RwSignal::new(bimestre_do_mes(mes));
    let aula_n = RwSignal::new(1u32);
    let (turmas, set_turmas) = signal::<Vec<TurmaRelatorio>>(Vec::new());
    let (ep, set_ep) = signal::<Option<VisaoEp>>(None);
    spawn_local(async move {
        set_turmas.set(chamar::<Vec<TurmaRelatorio>>("relatorio_turmas", Nada {}).await.unwrap_or_default());
        set_ep.set(chamar::<VisaoEp>("ep", Nada {}).await.ok().filter(|e| e.fonte.starts_with("seus dados")));
    });

    let pronto = move || tipo.get().is_some_and(|t| !t.pede_turma() || turma.get().is_some());
    // o documento (título, texto) do que foi escolhido
    let documento = move || -> Option<Result<(String, String), String>> {
        let t = tipo.get()?;
        if !pronto() {
            return None;
        }
        let c = componente.get();
        let tu = turma.get().unwrap_or_default();
        let nome_c = nome_componente(&c).unwrap_or(&c).to_owned();
        let sem_aula = || Err("Esse componente não tem aulas nesse bimestre no escopo oficial. Troque o componente ou o bimestre.".to_owned());
        let com_turma = |base: &str| if tu.is_empty() { base.to_owned() } else { format!("{base} - {tu}") };
        Some(match t {
            TipoDoc::Recuperacao => plano_recuperacao(&c, bimestre.get(), "", &tu)
                .map(|x| (com_turma(&format!("Plano de recuperação - {nome_c}")), x))
                .map_or_else(sem_aula, Ok),
            TipoDoc::Compensacao => plano_compensacao(&c, bimestre.get(), "", &tu)
                .map(|x| (com_turma(&format!("Compensação de ausências - {nome_c}")), x))
                .map_or_else(sem_aula, Ok),
            TipoDoc::AulaEventual => aula_eventual(&c, &data_hoje, aula_n.get())
                .map(|x| (format!("Aula de última hora - {nome_c}"), x))
                .map_or_else(sem_aula, Ok),
            TipoDoc::RelatorioTurma => match turmas.with(|v| v.iter().find(|x| x.turma == tu).cloned()) {
                Some(x) => Ok((format!("Relatório da turma {tu}"), relatorio_turma_texto(&x))),
                None => Err("Sem leitura dessa turma no aparelho: em Painel do aluno, toque em Ler agora.".to_owned()),
            },
            TipoDoc::Fechamento => {
                let ps = crate::fechamento::passos(ep.get().as_ref(), Some(&turmas.get()));
                Ok(("Fechamento do bimestre".to_owned(), crate::fechamento::texto_documento(&ps)))
            }
        })
    };

    let etapas = move || {
        let feitas = [tipo.get().is_some(), tipo.get().is_some_and(|t| !t.pede_turma()) || turma.get().is_some(), false];
        let mut estados = crate::pecas::estados_em_ordem(&feitas);
        if pronto() {
            estados[2] = EstadoEtapa::Atual;
        }
        vec![("Tipo".to_owned(), estados[0]), ("Turma".to_owned(), estados[1]), ("Pronto".to_owned(), estados[2])]
    };

    let tipos = TipoDoc::TODOS
        .iter()
        .map(|&t| {
            view! {
                <button class="chip" class:ativo=move || tipo.get() == Some(t) aria-pressed=move || (tipo.get() == Some(t)).to_string()
                    on:click=move |_| { tipo.set(Some(t)); turma.set(None); }>{t.nome()}</button>
            }
        })
        .collect::<Vec<_>>();
    let opcoes_comp = COMPONENTES
        .iter()
        .map(|c| view! { <option value=*c>{nome_componente(c).unwrap_or(c).to_owned()}</option> })
        .collect::<Vec<_>>();

    view! {
        <section class="central-docs" aria-label="Central de documentos">
            {move || view! { <Etapas itens=etapas()/> }}
            <h3>"1. Que documento?"</h3>
            <div class="chips">{tipos}</div>
            {move || tipo.get().filter(|t| t.pede_turma()).map(|t| {
                let lista = turmas.get();
                let botoes = lista
                    .iter()
                    .map(|x| {
                        let nome = x.turma.clone();
                        let n2 = nome.clone();
                        view! {
                            <button class="chip turma" class:ativo=move || turma.get().as_deref() == Some(n2.as_str())
                                on:click=move |_| turma.set(Some(nome.clone()))>{x.turma.clone()}</button>
                        }
                    })
                    .collect::<Vec<_>>();
                let vazio = lista.is_empty();
                view! {
                    <h3>"2. Para qual turma?"</h3>
                    <div class="chips">
                        {botoes}
                        {(t != TipoDoc::RelatorioTurma).then(|| view! {
                            <button class="chip" class:ativo=move || turma.get().as_deref() == Some("")
                                on:click=move |_| turma.set(Some(String::new()))>"Sem turma"</button>
                        })}
                    </div>
                    {vazio.then(|| view! { <p class="dica">"As turmas aparecem depois da primeira leitura da plataforma (Painel do aluno > Ler agora)."</p> })}
                }
            })}
            {move || tipo.get().filter(|t| t.pede_componente()).map(|t| view! {
                <div class="planos-campos">
                    <label>"Componente"
                        <select prop:value=move || componente.get()
                            on:change=move |ev| { let v = event_target_value(&ev); guardar("ordoc.doc.componente", &v); componente.set(v); }>
                            {opcoes_comp.clone()}
                        </select>
                    </label>
                    {if t == TipoDoc::AulaEventual {
                        view! {
                            <label>"Aula da semana"
                                <select on:change=move |ev| aula_n.set(event_target_value(&ev).parse().unwrap_or(1))>
                                    <option value="1">"1ª"</option><option value="2">"2ª"</option>
                                    <option value="3">"3ª"</option><option value="4">"4ª"</option>
                                </select>
                            </label>
                        }.into_any()
                    } else {
                        view! {
                            <label>"Bimestre"
                                <select prop:value=move || bimestre.get().to_string()
                                    on:change=move |ev| bimestre.set(event_target_value(&ev).parse().unwrap_or(4))>
                                    <option value="1">"1º"</option><option value="2">"2º"</option>
                                    <option value="3">"3º"</option><option value="4">"4º"</option>
                                </select>
                            </label>
                        }.into_any()
                    }}
                </div>
            })}
            {move || documento().map(|r| match r {
                Err(e) => view! { <p class="erro">{e}</p> }.into_any(),
                Ok((titulo, texto)) => {
                    let limpo = texto.clone();
                    view! {
                        <h3>"3. Pronto"</h3>
                        <p class="dica">{format!("\"{titulo}\": escolha o formato. Nada sai do aparelho sem o seu toque no Compartilhar.")}</p>
                        <crate::BotaoDocumento titulo=titulo texto=texto canva=true/>
                        <button class="botao" on:click=move |_| copiar(&limpo)>"Copiar o texto"</button>
                    }.into_any()
                }
            })}
        </section>
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use ordoc_core::relatorio_turma::AlunoEmRisco;

    #[test]
    fn bimestre_pelo_mes() {
        assert_eq!(bimestre_do_mes(3), 1);
        assert_eq!(bimestre_do_mes(6), 2);
        assert_eq!(bimestre_do_mes(9), 3);
        assert_eq!(bimestre_do_mes(11), 4);
    }

    #[test]
    fn relatorio_da_turma_so_tem_numeros_nunca_nome() {
        let t = TurmaRelatorio {
            turma: "2B".into(),
            alunos: 30,
            risco_falta: 2,
            risco_nota: 5,
            atencao_falta: 1,
            com_faltas: 30,
            em_risco: vec![AlunoEmRisco { nome: "Fulano Ficticio da Silva".into(), materias: vec![] }],
        };
        let s = relatorio_turma_texto(&t);
        assert!(!s.contains("Fulano"), "nome nunca entra no documento");
        assert!(s.contains("Em risco por falta (presença abaixo de 75%): 2"));
        assert!(s.contains("Compensação de ausências") && s.contains("Plano de recuperação"));
        assert!(s.starts_with("# Relatório da turma 2B"));
    }

    #[test]
    fn so_os_planos_pedem_turma_e_componente() {
        assert!(TipoDoc::Recuperacao.pede_turma() && TipoDoc::Recuperacao.pede_componente());
        assert!(!TipoDoc::Fechamento.pede_turma() && !TipoDoc::Fechamento.pede_componente());
        assert!(!TipoDoc::AulaEventual.pede_turma() && TipoDoc::AulaEventual.pede_componente());
        assert!(TipoDoc::RelatorioTurma.pede_turma() && !TipoDoc::RelatorioTurma.pede_componente());
    }
}
