// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useEffect, useState } from "react";
import { Loader2, Radar } from "lucide-react";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogTitle,
} from "@/components/ui/dialog";
import { known, ms, t } from "./i18n";
import type { Request } from "./types";
import { useDark } from "./theme";

type Found = { ip: string; ms: number };

/**
 * Tests a server behind Cloudflare at other Cloudflare addresses and moves it to the one the user picks. Its domain
 * stays as SNI and Host, so only the address the network sees changes.
 */
export function CleanIpDialog({
  server,
  onClose,
  onMoved,
  call,
}: {
  server: { id: string; name: string } | null;
  onClose: () => void;
  onMoved: (newId: string) => void;
  call: <T>(req: Request, opts?: { quiet?: boolean }) => Promise<T>;
}) {
  const dark = useDark();
  // Tagged with the opening it answers, so each opening scans again.
  const [scan, setScan] = useState<{
    for: object;
    found?: Found[];
    error?: string;
  } | null>(null);
  const [moving, setMoving] = useState<string | null>(null);
  const cur = server && scan?.for === server ? scan : null;
  const scanning = server != null && cur == null;

  useEffect(() => {
    if (!server) return;
    let live = true;
    const req = server;
    call<Found[]>({ type: "scan_clean_ips", id: req.id }, { quiet: true })
      .then((found) => live && setScan({ for: req, found }))
      .catch((e) => live && setScan({ for: req, error: known(String(e)) }));
    return () => {
      live = false;
      // Closing the dialog stops the scan, so opening it again doesn't run two.
      void call({ type: "cancel_clean_scan" }, { quiet: true }).catch(() => {});
    };
  }, [server, call]);

  const use = async (ip: string) => {
    if (!server || moving) return;
    setMoving(ip);
    try {
      const r = await call<{ id: string }>(
        { type: "use_clean_ip", id: server.id, ip },
        { quiet: true },
      );
      onMoved(r.id);
    } catch (e) {
      setScan({ for: server, found: cur?.found, error: known(String(e)) });
    } finally {
      setMoving(null);
    }
  };

  return (
    <Dialog open={server != null} onOpenChange={(o) => !o && onClose()}>
      <DialogContent className={`hy-dlg auth-dlg${dark}`}>
        <div className="add-head">
          <DialogTitle>
            <Radar size={16} aria-hidden />{" "}
            {t("Clean Cloudflare address for {name}", {
              name: server?.name ?? "",
            })}
          </DialogTitle>
          <DialogDescription>
            {t(
              "Networks slow or block some Cloudflare addresses and not others. TunRay tries this server at about 100 of them, keeping its domain, and lists the ones it works at.",
            )}
          </DialogDescription>
        </div>
        <div className="auth-form">
          <p className="trust-note" role="status">
            {scanning && (
              <>
                <Loader2 size={14} className="animate-spin" aria-hidden />{" "}
                {t("Trying addresses. This takes up to a minute.")}
              </>
            )}
            {cur?.found &&
              cur.found.length === 0 &&
              t(
                "It worked at none of them. The server may not be behind Cloudflare, or it's down. Try again later.",
              )}
            {cur?.found &&
              cur.found.length > 0 &&
              t("Worked at {n} of them.", { n: cur.found.length })}
          </p>
          {cur?.found && cur.found.length > 0 && (
            <div className="clean-list" role="list">
              {cur.found.map((f) => (
                <div className="clean-row" role="listitem" key={f.ip}>
                  <bdi className="clean-ip" dir="ltr">
                    {f.ip}
                  </bdi>
                  <span className="clean-ms">{ms(f.ms)}</span>
                  <button
                    type="button"
                    className="btn ghost small"
                    aria-disabled={moving != null}
                    onClick={() => void use(f.ip)}
                  >
                    {moving === f.ip && (
                      <Loader2 size={13} className="animate-spin" aria-hidden />
                    )}
                    {t("Use")}
                  </button>
                </div>
              ))}
            </div>
          )}
          {cur?.error && (
            <p className="auth-err" role="alert">
              {cur.error}
            </p>
          )}
          <div className="add-foot">
            <button type="button" className="btn ghost" onClick={onClose}>
              {t("Close")}
            </button>
          </div>
        </div>
      </DialogContent>
    </Dialog>
  );
}
