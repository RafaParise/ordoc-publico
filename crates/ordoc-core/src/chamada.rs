//! Replicar a chamada do dia: o professor fez a chamada em UMA aula da turma e as outras aulas da mesma turma no
//! mesmo dia ficaram sem frequência (amarelas ou brancas no Professor Presente). O plano aqui só DESCREVE o que
//! copiar (de qual aula para quais), a partir das cores do Professor Presente; quem lê as faltas da aula de origem
//! e lança nas outras é o fluxo do Diário de Classe, com o "sim" do professor para o lote (receita
//! `diario-lancar-frequencia-e-registro`, origem da chamada nº 2).
//!
//! Limites: só aula DADA (a que está no modal do dia), só dentro do prazo do professor (5 dias corridos contando o
//! dia da aula) e nunca para aula vermelha (sem aula/afastamento). Os mesmos números de chamada ausentes vão para as
//! outras aulas; quem saiu no meio do dia o professor ajusta na prévia antes do "sim".

use serde::{Deserialize, Serialize};

use crate::visao::{AulaDiaVisao, AulasDoDiaVisao};
use crate::presenca_professor::{dia_juliano, JanelasEdicao};

/// Uma aula do dia (horário e disciplina; a turma e a escola estão na [`Replicacao`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AulaDoDia {
    pub inicio: String,
    pub fim: String,
    pub disciplina: String,
    pub cor: String,
}

impl From<&AulaDiaVisao> for AulaDoDia {
    fn from(a: &AulaDiaVisao) -> Self {
        AulaDoDia { inicio: a.inicio.clone(), fim: a.fim.clone(), disciplina: a.disciplina.clone(), cor: a.cor.clone() }
    }
}

/// O que copiar num dia para uma turma.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Replicacao {
    /// AAAA-MM-DD.
    pub data: String,
    pub escola: String,
    pub turma: String,
    /// A aula verde (chamada e registro lançados pelo professor): de onde vêm as faltas.
    pub origem: AulaDoDia,
    /// As aulas da mesma turma no dia sem chamada (amarelas ou brancas).
    pub destinos: Vec<AulaDoDia>,
    /// Ainda dá para o professor lançar (5 dias corridos contando o dia da aula)? Fora do prazo: só pela gestão.
    pub no_prazo: bool,
}

fn sem_chamada(cor: &str) -> bool {
    matches!(cor, "amarelo" | "branco")
}

/// O plano de replicação dos dias lidos no Professor Presente (`hoje` AAAA-MM-DD, fuso de Brasília).
pub fn plano_de_replicacao(dias: &[AulasDoDiaVisao], hoje: &str) -> Vec<Replicacao> {
    let mut plano = Vec::new();
    for dia in dias {
        // o dia só vale pelo próprio modal (a grade de outra semana não prova aula dada)
        if dia.referencia != dia.data {
            continue;
        }
        let mut turmas: Vec<(&str, &str)> = dia.aulas.iter().map(|a| (a.escola.as_str(), a.turma.as_str())).collect();
        turmas.sort_unstable();
        turmas.dedup();
        for (escola, turma) in turmas {
            let da_turma: Vec<&AulaDiaVisao> =
                dia.aulas.iter().filter(|a| a.escola == escola && a.turma == turma).collect();
            let Some(origem) = da_turma.iter().find(|a| a.cor == "verde") else { continue };
            let destinos: Vec<AulaDoDia> =
                da_turma.iter().filter(|a| sem_chamada(&a.cor)).map(|a| AulaDoDia::from(*a)).collect();
            if destinos.is_empty() {
                continue;
            }
            let passados = dia_juliano(hoje).and_then(|h| dia_juliano(&dia.data).map(|d| h - d));
            let no_prazo = passados.is_ok_and(|d| (0..JanelasEdicao::default().professor).contains(&d));
            plano.push(Replicacao {
                data: dia.data.clone(),
                escola: escola.to_owned(),
                turma: turma.to_owned(),
                origem: AulaDoDia::from(*origem),
                destinos,
                no_prazo,
            });
        }
    }
    plano
}

#[cfg(test)]
mod testes {
    use super::*;

    fn aula(inicio: &str, turma: &str, disciplina: &str, cor: &str) -> AulaDiaVisao {
        AulaDiaVisao {
            inicio: inicio.into(),
            fim: String::new(),
            escola: "EE Ficticia".into(),
            turma: turma.into(),
            disciplina: disciplina.into(),
            cor: cor.into(),
        }
    }

    #[test]
    fn copia_da_aula_verde_para_as_outras_da_turma_no_dia() {
        let dias = vec![
            AulasDoDiaVisao {
                data: "2026-11-17".into(),
                referencia: "2026-11-17".into(),
                aulas: vec![
                    aula("07:00", "2A", "Redes", "verde"),
                    aula("07:50", "2A", "Ágeis", "branco"),
                    aula("08:40", "2A", "Ágeis", "amarelo"),
                    aula("09:30", "3B", "Back-End", "branco"), // sem aula verde na turma: não há de onde copiar
                    aula("10:20", "2C", "Lógica", "verde"),
                ],
            },
            // grade de outra semana (dia sem modal): não prova aula dada
            AulasDoDiaVisao {
                data: "2026-11-18".into(),
                referencia: "2026-11-11".into(),
                aulas: vec![aula("07:00", "2A", "Redes", "verde"), aula("07:50", "2A", "Ágeis", "branco")],
            },
        ];
        let p = plano_de_replicacao(&dias, "2026-11-18");
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].turma, "2A");
        assert_eq!(p[0].origem.disciplina, "Redes");
        assert_eq!(p[0].destinos.len(), 2);
        assert!(p[0].no_prazo);
        // 5 dias corridos contando o dia da aula: a aula de 17/11 ainda entra em 21/11, não em 22/11
        assert!(plano_de_replicacao(&dias, "2026-11-21")[0].no_prazo);
        assert!(!plano_de_replicacao(&dias, "2026-11-22")[0].no_prazo);
    }
}
