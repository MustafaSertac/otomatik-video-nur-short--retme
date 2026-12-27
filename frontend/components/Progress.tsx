import type { Job } from "@/lib/api";

export function Progress({ job, onCancel }: { job: Job; onCancel?: () => void }) {
  return (
    <div className="progress" role="status">
      <progress max={1} value={job.progress} aria-label="İlerleme" />
      <span>{job.message}</span>
      {onCancel && <button type="button" className="quiet" onClick={onCancel}>İptal et</button>}
    </div>
  );
}
