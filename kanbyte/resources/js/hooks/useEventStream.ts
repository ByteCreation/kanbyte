import { useEffect, useRef, useState } from 'react';

import type { EventRow } from '../types/board';

// The SSE live-update hook (Phase F-1; task 6.7; design decision 4).
//
// Wire format (the E-1b convention the framework's `useEventStream` hooks
// follow — `@laravel/stream-react` is not a dependency here, so the hook is
// implemented directly against the browser's EventSource):
//
// - the server pushes one `update`-named frame per event-log row
//   (`GET /api/events/stream`), id = the global sequence number,
//   data = the row's JSON;
// - the stream ends with a final `update` frame whose data is `</stream>`
//   when the server shuts down — we close the connection there (so the
//   browser does NOT auto-reconnect) and reconnect manually with backoff,
//   which is how a restarted server is picked up;
// - network errors are left to EventSource's NATIVE reconnect, which sends
//   the `Last-Event-ID` header — the server replays every event after the
//   cursor, so no event is missed across a disconnect (the resume anchor);
//   a manual reconnect (after `</stream>`) cannot carry that header, so the
//   server replays the whole log — harmless, because the consumer's response
//   to an event is an idempotent board reload.
//
// Auth: a plain EventSource cannot set headers; the API's scoped-token
// middleware treats a missing bearer token as the HumanUi channel, which
// carries every scope (tickets:read — the stream's scope). Single user, no
// login (gap G5), so this is the intended UI path.
//
// Portability (decision 12): the URL is relative — the page's own origin
// serves both the Inertia page and `/api` (the Rust binary in dev, nginx in
// production), so no host/port is baked in.

/** The stream's end-of-stream sentinel (framework convention). */
const STREAM_END = '</stream>';

const INITIAL_BACKOFF_MS = 1_000;
const MAX_BACKOFF_MS = 15_000;

export interface EventStreamState {
    /** True while a stream connection is open (drives the "Live" indicator). */
    connected: boolean;
}

/**
 * Subscribes to the live event stream and invokes `onEvent` for every
 * event-log frame. The callback is kept in a ref, so the subscription is
 * established once and never re-established by re-renders.
 */
export function useEventStream(onEvent: (event: EventRow) => void): EventStreamState {
    const [connected, setConnected] = useState(false);
    const callback = useRef(onEvent);

    useEffect(() => {
        callback.current = onEvent;
    }, [onEvent]);

    useEffect(() => {
        let source: EventSource | null = null;
        let reconnectTimer: number | null = null;
        let backoff = INITIAL_BACKOFF_MS;
        let disposed = false;

        const scheduleReconnect = () => {
            if (disposed || reconnectTimer !== null) {
                return;
            }
            reconnectTimer = window.setTimeout(() => {
                reconnectTimer = null;
                connect();
            }, backoff);
            backoff = Math.min(backoff * 2, MAX_BACKOFF_MS);
        };

        const connect = () => {
            if (disposed) {
                return;
            }
            source = new EventSource('/api/events/stream');

            source.addEventListener('open', () => {
                setConnected(true);
            });

            source.addEventListener('update', (message: MessageEvent<string>) => {
                if (message.data === STREAM_END) {
                    // Server shutdown: close so the browser does not
                    // auto-reconnect; reconnect manually (backoff) — the new
                    // instance picks up from here.
                    source?.close();
                    source = null;
                    setConnected(false);
                    scheduleReconnect();
                    return;
                }
                try {
                    const event = JSON.parse(message.data) as EventRow;
                    // A delivered frame proves the stream is healthy: reset
                    // the backoff and hand the frame to the consumer.
                    backoff = INITIAL_BACKOFF_MS;
                    setConnected(true);
                    callback.current(event);
                } catch {
                    // A malformed frame is skipped, never fatal — the next
                    // frame (or the native reconnect) keeps the board live.
                }
            });

            source.addEventListener('error', () => {
                setConnected(false);
                // EventSource reconnects natively while in CONNECTING state
                // (sending Last-Event-ID — the resume path). Only a CLOSED
                // connection (ours) needs the manual backoff reconnect.
                if (source?.readyState === EventSource.CLOSED) {
                    scheduleReconnect();
                }
            });
        };

        connect();

        return () => {
            disposed = true;
            if (reconnectTimer !== null) {
                window.clearTimeout(reconnectTimer);
            }
            source?.close();
        };
    }, []);

    return { connected };
}
