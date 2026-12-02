import { m } from "./paraglide/messages.js";

export interface BatchRound {
  number: number;
  experimentId: string | null;
  runId: string | null;
  phase: string;
  evidenceStatus: string | null;
}

export interface BatchStatus {
  campaignId: string;
  updatedAt: string;
  target: number;
  completed: number;
  verified: number;
  invalid: number;
  blocked: string | null;
  last: BatchRound | null;
  current: BatchRound | null;
  next: number | null;
}

export class BatchUnavailableError extends Error {}

const object = (v: unknown): v is Record<string, unknown> => v !== null && typeof v === "object" && !Array.isArray(v);
const text = (v: unknown): v is string => typeof v === "string" && v.trim().length > 0;
const nullableText = (v: unknown): v is string | null => v === null || text(v);
const count = (v: unknown): v is number => typeof v === "number" && Number.isSafeInteger(v) && v >= 0;
const roundNumber = (v: unknown): v is number => count(v) && v > 0;
const round = (v: unknown): v is BatchRound | null => v === null || (object(v) && roundNumber(v.number) && nullableText(v.experimentId) && nullableText(v.runId) && text(v.phase) && nullableText(v.evidenceStatus));

export function readBatchStatus(response: unknown): BatchStatus | null {
  const b = object(response) ? response.batch : undefined;
  if (b === null) return null;
  if (!object(b) || !text(b.campaignId) || !text(b.updatedAt) || !Number.isFinite(Date.parse(b.updatedAt)) ||
    !count(b.target) || !count(b.completed) || !count(b.verified) || !count(b.invalid) || !nullableText(b.blocked) ||
    !round(b.last) || !round(b.current) || !(b.next === null || roundNumber(b.next))) throw new Error(m.batch_bad_record());
  const { campaignId, updatedAt, target, completed, verified, invalid, blocked, last, current, next } = b;
  return { campaignId, updatedAt, target, completed, verified, invalid, blocked, last, current, next };
}
