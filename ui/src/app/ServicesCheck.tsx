// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useState } from "react";
import { Globe, Loader2 } from "lucide-react";
import { known, ms, t } from "./i18n";
import type { Request, ServiceCheck } from "./types";

type Call = <T>(req: Request, opts?: { quiet?: boolean }) => Promise<T>;

const NAMES: Record<string, string> = {
  telegram: "Telegram",
  youtube: "YouTube",
  instagram: "Instagram",
  chatgpt: "ChatGPT",
};

/** Opens a few services people care about through one server, on request, and says which work. */
export function ServicesCheck({
  id,
  call,
  disabled,
}: {
  id: string;
  call: Call;
  disabled: boolean;
}) {
  const [state, setState] = useState<{
    busy: boolean;
    got?: ServiceCheck[];
    error?: string;
  }>({ busy: false });
  const run = async () => {
    if (state.busy || disabled) return;
    setState({ busy: true });
    try {
      setState({
        busy: false,
        got: await call<ServiceCheck[]>(
          { type: "check_services", id },
          { quiet: true },
        ),
      });
    } catch (e) {
      setState({ busy: false, error: known(String(e)) });
    }
  };
  return (
    <div>
      <div className="gh">{t("Services")}</div>
      <div role="status">
        {(state.got || state.error) && (
          <div className="grp">
            {state.got?.map((c) => (
              <div className="kv" key={c.service}>
                <span>{NAMES[c.service] ?? c.service}</span>
                <span className={c.reach === "opens" ? undefined : "muted"}>
                  {c.reach === "opens"
                    ? t("Opens, {ms}", { ms: ms(c.ms) })
                    : c.reach === "refused"
                      ? t("Refuses this country")
                      : t("Doesn't open")}
                </span>
              </div>
            ))}
            {state.error && <p className="via-note">{state.error}</p>}
          </div>
        )}
      </div>
      <button
        className="btn ghost small speed-btn"
        aria-disabled={disabled || state.busy}
        onClick={() => void run()}
        title={t(
          "Opens Telegram, YouTube, Instagram and ChatGPT through this server.",
        )}
      >
        {state.busy ? (
          <Loader2 size={13} className="animate-spin" aria-hidden />
        ) : (
          <Globe size={13} aria-hidden />
        )}
        {state.busy
          ? t("Checking…")
          : state.got
            ? t("Check services again")
            : t("Check services")}
      </button>
    </div>
  );
}
