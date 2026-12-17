import type { ReactNode } from 'react';
import type { FeedbackDetails, FeedbackSeverity } from '../lib/feedback';

const severityLabels: Record<FeedbackSeverity, string> = {
  error: 'Error',
  warning: 'Warning',
  info: 'Information',
  success: 'Success',
};

export function Feedback({
  details, actions, id, announce = true, showTitle = true,
}: { details: FeedbackDetails; actions?: ReactNode; id?: string; announce?: boolean; showTitle?: boolean }) {
  const { severity, title, message, impact, resolution, code } = details;
  return <div id={id} className="feedback" data-severity={severity}
    role={announce ? severity === 'error' ? 'alert' : 'status' : undefined}>
    <div className="feedback-heading">
      <span className="feedback-severity">{severityLabels[severity]}</span>
      {showTitle && <strong>{title}</strong>}
    </div>
    <p>{message}</p>
    {impact && <p>{impact}</p>}
    {resolution && <p><strong>Next step</strong> {resolution}</p>}
    {code && <p className="feedback-code">Diagnostic code <code>{code}</code></p>}
    {actions && <div className="feedback-actions">{actions}</div>}
  </div>;
}
