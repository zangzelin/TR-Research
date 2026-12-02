import { useIsMutating, useMutation, useQuery } from "@tanstack/react-query";
import { ChevronDown, ChevronRight } from "lucide-react";
import { useId, useState } from "react";
import type { Run } from "../api";
import { BatchUnavailableError, type BatchRound } from "../batchStatus";
import { autoDir, fmtClock, fmtNumber, ltr } from "../i18n";
import { m } from "../paraglide/messages.js";
import { tabOpenGestureHandlers, type TabOpenIntent } from "../tabPreview";
import { useWorkspace } from "../workspace";
import { StatusBadge } from "./StatusBadge";
import { runDisplay } from "../runDisplay";
import { Button, Spinner } from "./ui";

interface Props {
  projectId: string;
  onOpenRun: (run: Run, intent: TabOpenIntent) => void;
}

const num = (n: number) => ltr(fmtNumber(n));
const phases = new Map<string, () => string>([
  ["new", m.batch_stage_new], ["generate_sent", m.batch_stage_generate_sent], ["idea_ready", m.batch_stage_idea_ready],
  ["promote_sent", m.batch_stage_promote_sent], ["implement_pending", m.batch_stage_implement_pending],
  ["implement_sent", m.batch_stage_implement_sent], ["await_evidence", m.batch_stage_await_evidence], ["settled", m.batch_stage_settled],
]);
const evidence = new Map<string, () => string>([
  ["verified", m.bench_run_verified], ["invalid", m.bench_run_invalid], ["pending", m.bench_run_pending], ["historical", m.bench_run_historical],
]);

function RoundRecord({ round, label, run, checked, onOpenRun }: Props & {
  round: BatchRound; label: string; run?: Run; checked: boolean;
}) {
  return <section aria-label={label} className="space-y-1 py-2">
    <h3 className="m-0 text-sm font-semibold">{label}</h3>
    <p className="m-0 text-xs text-subtext">{m.batch_phase({ phase: autoDir(phases.get(round.phase)?.() ?? round.phase) })}{round.evidenceStatus && <> · {m.batch_evidence({ status: autoDir(evidence.get(round.evidenceStatus)?.() ?? round.evidenceStatus) })}</>}</p>
    {run ? <div className="flex flex-wrap items-center gap-2"><StatusBadge {...runDisplay(run)} /><Button size="small" {...tabOpenGestureHandlers<HTMLButtonElement>(intent => onOpenRun(run, intent))}>{m.research_view_run()}</Button></div>
      : checked && <p className="m-0 text-xs text-subtext">{m.batch_no_match()}</p>}
  </section>;
}

export function BatchStatusPanel(props: Props) {
  const { projectId } = props;
  const { api, queries, workspaceKey, queryClient, isCurrentScope } = useWorkspace();
  const [open, setOpen] = useState(false);
  const id = useId();
  const key = workspaceKey("getBatchStatus", projectId);
  const bindKey = workspaceKey("linkBatchFolder", projectId);
  const binding = useIsMutating({ mutationKey: bindKey, exact: true }) > 0;
  const status = useQuery({ queryKey: key, queryFn: ({ signal }) => api.getBatchStatus(projectId, signal), enabled: !binding, retry: false });
  const bind = useMutation({ mutationKey: bindKey, retry: false,
    mutationFn: () => api.linkBatchFolder(projectId),
    onMutate: () => queryClient.cancelQueries({ queryKey: key, exact: true }),
    onSuccess: batch => { if (isCurrentScope(key)) queryClient.setQueryData(key, batch); },
  });
  const batch = status.isSuccess ? status.data : null;
  const checkRecords = open && !!(batch?.current || batch?.last);
  const runs = useQuery({ ...queries.listRunsQuery(projectId), enabled: checkRecords });
  const experiments = useQuery({ ...queries.listExperimentsQuery(projectId), enabled: checkRecords });
  const checked = runs.isSuccess && experiments.isSuccess && Array.isArray(runs.data) && Array.isArray(experiments.data);
  function match(r: BatchRound | null | undefined) {
    if (!checked || !r?.runId || !r.experimentId || !experiments.data!.some(e => e?.id === r.experimentId && e.projectId === projectId)) return;
    return runs.data!.find(row => row?.id === r.runId && row.projectId === projectId && row.experimentId === r.experimentId);
  }
  const lastRun = match(batch?.last), currentRun = match(batch?.current);
  const sourcesError = checkRecords && (runs.error || experiments.error);
  const error = bind.error || status.error || sourcesError;
  const loading = status.isFetching || (checkRecords && (runs.isFetching || experiments.isFetching));
  const unavailable = status.error instanceof BatchUnavailableError;
  const Icon = open ? ChevronDown : ChevronRight;
  const settled = batch?.last && m.batch_settled({ number: num(batch.last.number) });
  const current = batch?.current && m.batch_current({ number: num(batch.current.number) });
  const next = batch?.next != null ? m.batch_next({ number: num(batch.next) }) : null;
  function refresh() {
    if (binding) return;
    bind.reset();
    void status.refetch({ cancelRefetch: false });
    if (checkRecords) { void runs.refetch({ cancelRefetch: false }); void experiments.refetch({ cancelRefetch: false }); }
  }
  return <section aria-label={m.batch_title()} className="rounded-lg border border-border bg-surface text-sm text-text">
    <h2 className="m-0"><Button variant="ghost" aria-expanded={open} aria-controls={id} aria-label={m.batch_title()} onClick={() => setOpen(!open)} className="h-auto min-h-10 w-full flex-wrap justify-start px-3 py-2 text-start whitespace-normal">
      <Icon size={16} aria-hidden className={!open ? "rtl:rotate-180" : undefined} /><span className="font-semibold">{m.batch_title()}</span>
      {!open && <span className="text-xs text-subtext">{current || settled}{(current || settled) && next && " · "}{next}{batch?.blocked && <> · {m.batch_pause()}</>}</span>}
    </Button></h2>
    <div id={id} hidden={!open} className="space-y-2 border-t border-divider-subtle px-3 py-3 wrap-anywhere">
      {(loading || binding) && <div role="status" className="flex items-center gap-2 text-subtext"><Spinner />{binding ? m.batch_choosing() : m.common_loading()}</div>}
      {error && <div role="alert">{unavailable ? m.batch_update() : m.common_failed_to_load({ error: bind.error ? m.batch_link() : sourcesError ? m.experiment_runs() : m.batch_title() })}
        {!unavailable && <details className="text-xs text-subtext"><summary className="w-fit cursor-pointer py-1">{m.onboarding_error_details()}</summary><bdi>{error.message}</bdi></details>}</div>}
      {batch ? <><p className="m-0 font-medium"><bdi>{batch.campaignId}</bdi> · <time className="text-xs font-normal text-subtext" dateTime={batch.updatedAt}>{m.usage_updated({ time: autoDir(fmtClock(Date.parse(batch.updatedAt))) })}</time></p>
        <p className="m-0">{m.batch_counts({ completed: num(batch.completed), target: num(batch.target), verified: num(batch.verified), invalid: num(batch.invalid) })}</p>
        <div className="divide-y divide-divider-subtle">{batch.last && settled && <RoundRecord {...props} checked={checked} round={batch.last} run={lastRun} label={settled} />}
          {batch.current && current && <RoundRecord {...props} checked={checked} round={batch.current} run={currentRun} label={current} />}
          {next && <p className="m-0 py-2 font-medium">{next}</p>}</div>
        {batch.blocked && <p className="m-0 rounded-md bg-accent-amber-subtle p-2 text-ink-amber">{m.batch_blocked({ reason: autoDir(batch.blocked) })}</p>}
        <p className="m-0 text-xs text-subtext">{m.batch_external()}</p>
      </> : status.isSuccess && <p className="m-0 text-subtext">{m.batch_empty()}</p>}
      <div className="flex flex-wrap gap-2"><Button size="small" disabled={loading || binding} onClick={refresh}>{m.batch_refresh()}</Button>
        {!unavailable && !status.isPending && <Button size="small" disabled={binding || loading} onClick={() => { if (!queryClient.isMutating({ mutationKey: bindKey, exact: true })) bind.mutate(); }}>{m.batch_link()}</Button>}</div>
    </div>
  </section>;
}
