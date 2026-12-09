//! Relatório do ano por turma (pedido do Rafael em 25/11/2026: "não deixar eles reprovarem de faltas ou notas"):
//! junta, para cada aluno e matéria, as faltas e a média estimada que o Painel do aluno já calcula (leitura da EP,
//! guardada cifrada no aparelho) e diz quem está em risco e o que fazer.
//!
//! Regras: presença mínima de 75% (LDB, art. 24, VI) -> faltas acima de 25% = risco por falta; acima de 20% =
//! atenção. Média estimada abaixo de 5 (o que falta conta como pendente) = risco por nota. A ação sugerida é do
//! escopo do Ordoc: compensação de ausências e plano de recuperação (tela Planos e aulas), na forma do regimento.
//! Nomes ficam só no aparelho (a tela mostra contagens e só mostra nomes com o toque do professor).

use serde::{Deserialize, Serialize};

use crate::portal_aluno::{montar_painel, AlunoPortal};

/// Situação de um aluno numa matéria.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Risco {
    /// Faltas acima de 25%: reprova por frequência se não compensar.
    Falta,
    /// Média estimada abaixo de 5.
    Nota,
    /// Faltas entre 20% e 25%.
    AtencaoFalta,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MateriaEmRisco {
    pub materia: String,
    pub riscos: Vec<Risco>,
    /// % de faltas (0 a 100), quando a matéria tem aulas dadas.
    pub faltas_pct: Option<f64>,
    pub media_estimada: Option<f64>,
    /// Atividades ainda não feitas (vermelhas).
    pub pendentes: usize,
    /// O que fazer, em uma frase.
    pub acao: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AlunoEmRisco {
    /// Nome completo (só na tela do aparelho, com o toque do professor).
    pub nome: String,
    pub materias: Vec<MateriaEmRisco>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TurmaRelatorio {
    pub turma: String,
    pub alunos: usize,
    pub risco_falta: usize,
    pub risco_nota: usize,
    pub atencao_falta: usize,
    /// Alunos com frequência na leitura (0 = a leitura não trouxe faltas: conferir no Diário de Classe).
    #[serde(default)]
    pub com_faltas: usize,
    /// Só quem tem algum risco, o mais grave primeiro.
    pub em_risco: Vec<AlunoEmRisco>,
}

fn acao(riscos: &[Risco], pendentes: usize) -> String {
    let mut partes = Vec::new();
    if riscos.contains(&Risco::Falta) {
        partes.push("compensação de ausências já (Planos e aulas) e busca ativa".to_owned());
    } else if riscos.contains(&Risco::AtencaoFalta) {
        partes.push("acompanhar a frequência e oferecer compensação".to_owned());
    }
    if riscos.contains(&Risco::Nota) {
        if pendentes > 0 {
            partes.push(format!("cobrar as {pendentes} atividade(s) pendente(s) e aplicar o plano de recuperação"));
        } else {
            partes.push("plano de recuperação com nova avaliação".to_owned());
        }
    }
    partes.join("; ")
}

/// Monta o relatório de todas as turmas (ordem alfabética de turma; dentro, risco por falta primeiro).
pub fn relatorio_turmas(alunos: &[AlunoPortal]) -> Vec<TurmaRelatorio> {
    use std::collections::BTreeMap;
    let mut turmas: BTreeMap<String, TurmaRelatorio> = BTreeMap::new();
    for a in alunos {
        let turma = a.painel.turma.trim().to_owned();
        let t = turmas.entry(turma.clone()).or_insert_with(|| TurmaRelatorio {
            turma,
            alunos: 0,
            risco_falta: 0,
            risco_nota: 0,
            atencao_falta: 0,
            com_faltas: 0,
            em_risco: Vec::new(),
        });
        t.alunos += 1;
        if a.painel.faltas.iter().any(|f| f.aulas_dadas > 0) {
            t.com_faltas += 1;
        }
        let Ok(p) = montar_painel(&a.painel) else { continue };
        let mut materias = Vec::new();
        for m in &p.materias {
            let mut riscos = Vec::new();
            let pct = m.faltas.as_ref().filter(|f| f.aulas_dadas > 0).map(|f| f.percentual);
            match pct {
                Some(x) if x > 25.0 => riscos.push(Risco::Falta),
                Some(x) if x > 20.0 => riscos.push(Risco::AtencaoFalta),
                _ => {}
            }
            if m.media_estimada.is_some_and(|x| x < 5.0) {
                riscos.push(Risco::Nota);
            }
            if !riscos.is_empty() {
                materias.push(MateriaEmRisco {
                    materia: m.nome.clone(),
                    acao: acao(&riscos, m.vermelhos),
                    riscos,
                    faltas_pct: pct,
                    media_estimada: m.media_estimada,
                    pendentes: m.vermelhos,
                });
            }
        }
        if materias.is_empty() {
            continue;
        }
        let tem = |r: Risco| materias.iter().any(|m| m.riscos.contains(&r));
        if tem(Risco::Falta) {
            t.risco_falta += 1;
        }
        if tem(Risco::Nota) {
            t.risco_nota += 1;
        }
        if tem(Risco::AtencaoFalta) && !tem(Risco::Falta) {
            t.atencao_falta += 1;
        }
        materias.sort_by(|x, y| x.riscos.cmp(&y.riscos));
        t.em_risco.push(AlunoEmRisco { nome: a.nome.clone(), materias });
    }
    let mut v: Vec<TurmaRelatorio> = turmas.into_values().collect();
    for t in &mut v {
        // mais grave primeiro: tem falta > tem nota > só atenção; depois mais matérias em risco
        t.em_risco.sort_by_key(|a| {
            let pior = a.materias.iter().flat_map(|m| m.riscos.iter()).min().copied();
            (pior, std::cmp::Reverse(a.materias.len()))
        });
    }
    v
}

/// Contagens agregadas (sem nome, nota individual nem RA) para o diagnóstico conferir o relatório: itens por situação
/// e quantos alunos têm a média das avaliadas >= 5 em todas as matérias. Serve para separar "turma em risco" de
/// "leitura incompleta" (25/11/2026: 94 de 94 em risco por nota).
pub fn contagens(alunos: &[AlunoPortal]) -> String {
    use crate::portal_aluno::{SituacaoEntrega as S, TipoItem};
    let (mut aval, mut aguard, mut por_fazer, mut reenviar, mut fora, mut sem_conta) = (0usize, 0usize, 0usize, 0usize, 0usize, 0usize);
    let (mut aval_ok, mut sem_avaliada) = (0usize, 0usize);
    for a in alunos {
        for i in &a.painel.itens {
            if !matches!(i.tipo, TipoItem::RegistroAula | TipoItem::TarefaSp | TipoItem::Outro) {
                sem_conta += 1;
                continue;
            }
            match (&i.situacao, i.nota.is_some()) {
                (S::NaoLiberada, _) => fora += 1,
                (S::NaoEntregue, _) => por_fazer += 1,
                (S::ReabertoParaReenvio, _) => reenviar += 1,
                (S::Entregue, true) => aval += 1,
                (S::Entregue, false) => aguard += 1,
            }
        }
        match montar_painel(&a.painel) {
            Ok(p) => {
                let medias: Vec<f64> = p.materias.iter().filter_map(|m| m.media_avaliadas).collect();
                if medias.is_empty() {
                    sem_avaliada += 1;
                } else if medias.iter().all(|x| *x >= 5.0) {
                    aval_ok += 1;
                }
            }
            Err(_) => sem_avaliada += 1,
        }
    }
    format!(
        "itens: {aval} avaliados, {aguard} esperando correção, {por_fazer} por fazer, {reenviar} para reenviar, \
         {fora} não liberados, {sem_conta} sem nota (Pause e Responda); alunos: {aval_ok} com média das avaliadas >= 5, \
         {sem_avaliada} sem nada avaliado"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::portal_aluno::{EntradaPainel, FaltasMateria};

    fn aluno(nome: &str, turma: &str, faltas: Vec<(&str, u32, u32)>) -> AlunoPortal {
        AlunoPortal {
            id: nome.to_lowercase(),
            nome: nome.into(),
            painel: EntradaPainel {
                primeiro_nome: nome.split(' ').next().unwrap_or("").into(),
                turma: turma.into(),
                atualizado_em: "25/11/2026 20:00".into(),
                itens: Vec::new(),
                faltas: faltas
                    .into_iter()
                    .map(|(m, dadas, f)| FaltasMateria { materia: m.into(), aulas_dadas: dadas, faltas: f })
                    .collect(),
            },
        }
    }

    #[test]
    fn falta_acima_de_25_por_cento_e_risco_e_entre_20_e_25_e_atencao() {
        // nomes fictícios
        let alunos = vec![
            aluno("Aluno Ficticio Um", "2ª X", vec![("Redes", 40, 12)]),
            aluno("Aluno Ficticio Dois", "2ª X", vec![("Redes", 40, 9)]),
            aluno("Aluno Ficticio Tres", "2ª X", vec![("Redes", 40, 2)]),
        ];
        let r = relatorio_turmas(&alunos);
        assert_eq!(r.len(), 1);
        let t = &r[0];
        assert_eq!((t.alunos, t.risco_falta, t.atencao_falta, t.com_faltas), (3, 1, 1, 3));
        assert_eq!(t.em_risco.len(), 2, "quem está em dia não entra");
        assert_eq!(t.em_risco[0].nome, "Aluno Ficticio Um", "o mais grave primeiro");
        assert!(t.em_risco[0].materias[0].acao.contains("compensação"));
    }

    #[test]
    fn contagens_nao_levam_nome() {
        let alunos = vec![aluno("Aluno Ficticio Um", "2ª X", vec![("Redes", 40, 2)])];
        let c = contagens(&alunos);
        assert!(!c.contains("Ficticio") && c.contains("1 sem nada avaliado"), "{c}");
    }

    #[test]
    fn turmas_separadas_e_sem_dados_sem_risco() {
        let alunos = vec![aluno("Aluno Ficticio A", "3ª Y", vec![]), aluno("Aluno Ficticio B", "2ª X", vec![("Redes", 0, 0)])];
        let r = relatorio_turmas(&alunos);
        assert_eq!(r.iter().map(|t| t.turma.as_str()).collect::<Vec<_>>(), vec!["2ª X", "3ª Y"]);
        assert!(r.iter().all(|t| t.em_risco.is_empty()));
        assert!(r.iter().all(|t| t.com_faltas == 0), "sem aula dada não há frequência");
    }
}
