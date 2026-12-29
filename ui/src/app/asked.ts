// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

/** When each server's delay and speed test was asked for. Several requests can run at once, so a server counts as
 * waiting until a result newer than its own request arrives. */
export type Asked = { real: ReadonlyMap<string, number>; speed: ReadonlyMap<string, number> }

export const NONE_ASKED: Asked = { real: new Map(), speed: new Map() }

const waits = (at: number | undefined, done: number | null | undefined) => at != null && !(done && done >= at)

export const waitsForDelay = (a: Asked, s: { id: string; tested_at?: number | null }) => waits(a.real.get(s.id), s.tested_at)
export const waitsForSpeed = (a: Asked, s: { id: string; speed_at?: number | null }) => waits(a.speed.get(s.id), s.speed_at)

/** The requests made after `time`. */
export const askedAfter = (m: ReadonlyMap<string, number>, time: number): ReadonlyMap<string, number> => new Map([...m].filter(([, at]) => at > time))
