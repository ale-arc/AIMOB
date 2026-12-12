import type { AppraisalDeletionImpact, BackupManifest, PeriodicBackupStatus } from '../client';

function countLabel(count: number, singular: string, plural: string): string {
  return `${count} ${count === 1 ? singular : plural}`;
}

/** Lists, in Portuguese, every record a cascaded appraisal deletion removes. */
export function describeDeletionImpact(impact: AppraisalDeletionImpact): string {
  return [
    countLabel(impact.revisions, 'revisão', 'revisões'),
    countLabel(impact.executions, 'execução', 'execuções'),
    countLabel(impact.framingReviews, 'enquadramento', 'enquadramentos'),
    countLabel(impact.decisions, 'decisão', 'decisões'),
    countLabel(impact.reports, 'laudo', 'laudos'),
    countLabel(impact.reportPdfs, 'PDF derivado', 'PDFs derivados'),
  ].join(', ');
}

/** Summarizes the record counts declared in a backup package manifest. */
export function describeBackupContents(manifest: BackupManifest): string {
  const { counts } = manifest;
  return [
    countLabel(counts.appraisals, 'avaliação', 'avaliações'),
    countLabel(counts.revisions, 'revisão', 'revisões'),
    countLabel(counts.decisions, 'decisão', 'decisões'),
    countLabel(counts.reports, 'laudo', 'laudos'),
    countLabel(counts.blobs, 'arquivo', 'arquivos'),
  ].join(', ');
}

/** Formats the package creation timestamp for display in pt-BR. */
export function formatBackupDate(createdAt: string): string {
  const date = new Date(createdAt);
  return Number.isNaN(date.getTime())
    ? createdAt
    : date.toLocaleString('pt-BR', { dateStyle: 'short', timeStyle: 'short' });
}

/** States when the last periodic backup of this machine was taken. */
export function describeLastBackup({ lastBackupAt }: PeriodicBackupStatus): string {
  return lastBackupAt
    ? `Último backup periódico: ${formatBackupDate(lastBackupAt)}.`
    : 'Nenhum backup periódico encontrado na pasta de destino.';
}
