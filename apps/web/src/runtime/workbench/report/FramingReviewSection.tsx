import type { ComponentProps } from 'react';
import type {
  FramingReview,
  RegressionMethodResult,
  RuntimeDocument,
  RuntimeExecution,
} from '@aimob/contracts';
import { FramingPanel } from '../../FramingPanel';
import { reviewOutcomeLabels } from '../shared/labels';
import type { ReportSelection } from '../useReportSelection';
import { PublishedFields } from '../../PublishedFields';

/** Julgamentos já registrados, cada um com todos os campos que selou, em tabela rotulada. */
export function FramingReviewHistory({ reviews }: { reviews: readonly FramingReview[] }) {
  return (
    <details>
      <summary>Histórico dos julgamentos</summary>
      {reviews.map(review => (
        <details key={review.id}>
          <summary>
            {review.document.recordedAt} · avaliando {review.document.subjectId} · execução{' '}
            {review.document.executionId} · {review.document.professionalName}
          </summary>
          <PublishedFields caption={`Julgamento ${review.id}`} value={review} />
        </details>
      ))}
    </details>
  );
}

/** Enquadramento da execução de regressão e escolha do julgamento que acompanha a decisão. */
export function FramingReviewSection({
  run,
  result,
  document,
  subjectId,
  selection,
  editable,
  reviews,
  matchingReviews,
  error,
  onRecord,
}: {
  run: RuntimeExecution;
  result: RegressionMethodResult;
  document: RuntimeDocument;
  subjectId: string;
  selection: ReportSelection;
  editable: boolean;
  reviews: FramingReview[] | undefined;
  matchingReviews: FramingReview[];
  error: Error | null;
  onRecord: ComponentProps<typeof FramingPanel>['onRecord'];
}) {
  const { professional, registration, framingReviewId, setFramingReviewId } = selection;
  return (
    <>
      <FramingPanel
        key={`${run.id}/${subjectId}`}
        evidence={result.compliance}
        requirements={result.review_requirements}
        projection={result.projections?.find(
          p => p.subject_property_id === subjectId,
        )}
        subjectId={subjectId}
        executionId={run.id}
        resultHash={run.resultHash ?? ''}
        snapshotHash={run.snapshotHash}
        professional={professional}
        registration={registration}
        editable={editable}
        transformed={result.dependent_transformation !== 'identity'}
        evidenceFiles={document.evidence ?? []}
        sample={document.sample}
        diagnostics={result.diagnostics}
        previousReviews={reviews ?? []}
        onRecord={onRecord}
      />
      <label>
        Julgamento para esta decisão
        <select
          value={
            matchingReviews.some(review => review.id === framingReviewId)
              ? framingReviewId
              : ''
          }
          onChange={e => setFramingReviewId(e.target.value)}
        >
          <option value="">Sem enquadramento registrado (pendência)</option>
          {matchingReviews.map(review => (
            <option key={review.id} value={review.id}>
              {review.document.recordedAt} ·{' '}
              {review.document.reviewOutcome
                ? reviewOutcomeLabels[review.document.reviewOutcome.status]
                : 'regime anterior'}{' '}
              · grau{' '}
              {review.document.framing.final_grade ?? 'não atingido'} ·{' '}
              {review.document.professionalName}
            </option>
          ))}
        </select>
      </label>
      <FramingReviewHistory reviews={reviews ?? []} />
      {error && (
        <p role="alert" className="runtime-error">
          {error.message}
        </p>
      )}
    </>
  );
}
