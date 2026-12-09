//! Fechamento do bimestre (pedido do Rafael, 25/11/2026: "já se prepare para o fechamento de notas"). Uma lista
//! do que falta, em ordem, com as contagens que o Ordoc já tem no aparelho (nada é lido do portal aqui):
//! correção pendente (EP e Tarefa SP), risco por falta (compensação) e por nota (recuperação), e os passos que ainda
//! são do professor no Diário. Só números, nunca nome (a tela pode estar compartilhada).

use leptos::prelude::*;
use leptos::task::spawn_local;
use ordoc_core::relatorio_turma::TurmaRelatorio;
use ordoc_core::visao::VisaoEp;
use serde::Serialize;

use crate::ponte::chamar;
use crate::Tela;

#[derive(Serialize)]
struct Nada {}

/// Um passo do fechamento: feito (verde) ou o que falta, e a tela que resolve.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PassoFechamento {
    pub titulo: &'static str,
    pub feito: bool,
    pub situacao: String,
    pub tela: Option<Tela>,
    pub botao: &'static str,
}

/// Monta os passos com o que se sabe (None = ainda não leu aquela parte).
pub(crate) fn passos(ep: Option<&VisaoEp>, turmas: Option<&[TurmaRelatorio]>) -> Vec<PassoFechamento> {
    let mut v = Vec::new();
    // 1. correção
    let (corrigir, situacao) = match ep {
        Some(e) => {
            let n_ep: u32 = e.tarefas.iter().map(|t| t.a_avaliar).sum();
            let n_sp: u32 = e.tarefasp.iter().map(|t| t.aguardando).sum();
            let n = n_ep + n_sp;
            (
                n,
                if n == 0 {
                    "Nada esperando nota na última leitura.".to_owned()
                } else {
                    format!("{n} envio(s) esperando nota ({n_ep} na EP, {n_sp} no Tarefa SP). Cada tarefa leva o seu \"sim\".")
                },
            )
        }
        None => (1, "Ainda não leu a plataforma: toque em Corrigir e em Atualizar.".to_owned()),
    };
    v.push(PassoFechamento {
        titulo: "1. Corrigir tudo nas plataformas",
        feito: corrigir == 0,
        situacao,
        tela: Some(Tela::Corrigir),
        botao: "Abrir Corrigir",
    });
    // 2 e 3. compensação e recuperação, pelo relatório por turma
    let (falta, nota, lidas, com_faltas) = match turmas {
        Some(t) => (
            t.iter().map(|x| x.risco_falta).sum::<usize>(),
            t.iter().map(|x| x.risco_nota).sum::<usize>(),
            !t.is_empty(),
            t.iter().map(|x| x.com_faltas).sum::<usize>() > 0,
        ),
        None => (0, 0, false, false),
    };
    v.push(PassoFechamento {
        titulo: "2. Compensação de ausências (faltas acima de 25%)",
        feito: lidas && com_faltas && falta == 0,
        situacao: if !lidas {
            "Ainda sem a leitura das turmas: atualize o Painel do aluno.".to_owned()
        } else if !com_faltas {
            "A leitura não trouxe as faltas: confira a frequência no Diário de Classe.".to_owned()
        } else if falta == 0 {
            "Ninguém acima do limite de faltas nas atividades lidas.".to_owned()
        } else {
            format!("{falta} estudante(s) acima do limite: aplique o plano de compensação e registre no Diário.")
        },
        tela: Some(Tela::Notas),
        botao: "Ver quem (por número)",
    });
    v.push(PassoFechamento {
        titulo: "3. Recuperação (média abaixo de 5)",
        feito: lidas && nota == 0,
        situacao: if !lidas {
            "Ainda sem a leitura das turmas.".to_owned()
        } else if nota == 0 {
            "Ninguém com média estimada abaixo de 5.".to_owned()
        } else {
            format!("{nota} estudante(s) com média estimada abaixo de 5: aplique o plano de recuperação.")
        },
        tela: Some(Tela::Planos),
        botao: "Planos de recuperação",
    });
    // 4 e 5: ainda do professor (o Ordoc não lança nota no Diário sem a receita do fechamento)
    v.push(PassoFechamento {
        titulo: "4. Lançar a nota do bimestre no Diário de Classe",
        feito: false,
        situacao: "Por enquanto é você no Diário: o Ordoc ainda não lança a nota de fechamento (falta a receita da \
                   tela de fechamento; toda escrita terá o seu \"sim\")."
            .to_owned(),
        tela: Some(Tela::Diario),
        botao: "Abrir o Diário",
    });
    v.push(PassoFechamento {
        titulo: "5. Conselho de classe",
        feito: false,
        situacao: "Leve o relatório por turma (tela Frequência e risco); os nomes só aparecem com o seu toque.".to_owned(),
        tela: Some(Tela::Notas),
        botao: "Relatório por turma",
    });
    v
}

/// O fechamento como documento para a coordenação (só contagens, sem nome): título por passo, situação em item.
pub(crate) fn texto_documento(ps: &[PassoFechamento]) -> String {
    let feitos = ps.iter().filter(|p| p.feito).count();
    let mut t = format!("{feitos} de {} passos prontos para fechar o bimestre.\n", ps.len());
    for p in ps {
        let estado = if p.feito { "feito" } else { "falta" };
        t.push_str(&format!("# {} ({estado})\n- {}\n", p.titulo, p.situacao));
    }
    t.push_str("Contagens do que o Ordoc leu no aparelho do professor; a nota e a frequência oficiais são as do Diário de Classe.\n");
    t
}

/// Nome do passo no stepper: sem o número (o stepper já numera) e sem o parêntese ("2. Compensação de ausências
/// (faltas acima de 25%)" vira "Compensação de ausências").
pub(crate) fn nome_curto(titulo: &str) -> String {
    let sem_num = titulo.trim_start_matches(|c: char| c.is_ascii_digit()).trim_start_matches(". ");
    sem_num.split(" (").next().unwrap_or(sem_num).trim().to_owned()
}

#[component]
pub fn FechamentoBimestre() -> impl IntoView {
    let (ep, set_ep) = signal::<Option<VisaoEp>>(None);
    let (turmas, set_turmas) = signal::<Option<Vec<TurmaRelatorio>>>(None);
    spawn_local(async move {
        set_ep.set(chamar::<VisaoEp>("ep", Nada {}).await.ok().filter(|e| e.fonte.starts_with("seus dados")));
        set_turmas.set(chamar::<Vec<TurmaRelatorio>>("relatorio_turmas", Nada {}).await.ok());
    });
    let ir = use_context::<WriteSignal<Tela>>();
    let lista = move || {
        let e = ep.get();
        let t = turmas.get();
        let ps = passos(e.as_ref(), t.as_deref());
        let feitos = ps.iter().filter(|p| p.feito).count();
        let total = ps.len();
        let doc = texto_documento(&ps);
        // stepper (v2, fase 4): feitas em verde, a primeira que falta em azul, as outras depois
        let estados = crate::pecas::estados_em_ordem(&ps.iter().map(|p| p.feito).collect::<Vec<_>>());
        let etapas: Vec<(String, crate::pecas::EstadoEtapa)> =
            ps.iter().zip(estados).map(|(p, e)| (nome_curto(p.titulo), e)).collect();
        let itens = ps
            .into_iter()
            .map(|p| {
                let tela = p.tela;
                view! {
                    <article class="item" class:completa=p.feito class:vencendo=!p.feito>
                        <header>
                            <h3>{p.titulo}</h3>
                            <span class="selo">{if p.feito { "feito ✓" } else { "falta" }}</span>
                        </header>
                        <p class="acao">{p.situacao}</p>
                        {tela.map(|t| view! {
                            <button class="botao" on:click=move |_| { if let Some(ir) = ir { ir.set(t); } }>{p.botao}</button>
                        })}
                    </article>
                }
            })
            .collect::<Vec<_>>();
        view! {
            <p class="grande">{format!("{feitos} de {total} passos prontos para fechar o bimestre.")}</p>
            <crate::pecas::Etapas itens=etapas/>
            <div class="lista">{itens}</div>
            <crate::BotaoDocumento titulo="Fechamento do bimestre".to_owned() texto=doc/>
        }
    };
    view! {
        <details class="topico" open>
            <summary><span class="topico-nome">"Fechamento do bimestre"</span>
                <span class="meta">"o que falta, em ordem"</span></summary>
            {lista}
            <p class="meta">"Contagens do que o Ordoc já leu neste aparelho; a nota e a frequência oficiais são as do Diário."</p>
        </details>
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn sem_leitura_nada_fica_verde_e_os_passos_do_diario_seguem_do_professor() {
        let p = passos(None, None);
        assert_eq!(p.len(), 5);
        assert!(p.iter().all(|x| !x.feito));
        assert!(p[0].situacao.contains("Ainda não leu"));
    }

    #[test]
    fn nome_do_stepper_sem_numero_nem_parentese() {
        assert_eq!(nome_curto("2. Compensação de ausências (faltas acima de 25%)"), "Compensação de ausências");
        assert_eq!(nome_curto("1. Corrigir tudo nas plataformas"), "Corrigir tudo nas plataformas");
        assert_eq!(nome_curto("Sem número"), "Sem número");
    }

    #[test]
    fn documento_tem_um_subtitulo_por_passo_e_nenhum_nome() {
        let t = texto_documento(&passos(None, None));
        assert_eq!(t.matches("\n# ").count(), 5);
        assert!(t.starts_with("0 de 5 passos"));
    }

    #[test]
    fn turmas_sem_risco_ficam_verdes() {
        let t: Vec<TurmaRelatorio> = serde_json::from_value(serde_json::json!([
            {"turma": "2A", "alunos": 30, "risco_falta": 0, "risco_nota": 2, "atencao_falta": 1, "com_faltas": 28, "em_risco": []}
        ]))
        .unwrap();
        let p = passos(None, Some(&t));
        assert!(p[1].feito, "sem risco por falta");
        assert!(!p[2].feito);
        assert!(p[2].situacao.starts_with("2 estudante(s)"));
        let sem: Vec<TurmaRelatorio> = serde_json::from_value(serde_json::json!([
            {"turma": "2A", "alunos": 30, "risco_falta": 0, "risco_nota": 0, "atencao_falta": 0, "em_risco": []}
        ]))
        .unwrap();
        let p = passos(None, Some(&sem));
        assert!(!p[1].feito, "leitura sem faltas não vira verde");
        assert!(p[1].situacao.contains("Diário"));
    }
}
