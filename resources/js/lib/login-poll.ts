import { useEffect, useRef, useState } from 'react';

/**
 * The login pages' `wire:poll.4s="checkAuth"`: asks `statusUrl` every four seconds and, once it answers a URL,
 * navigates there. While that navigation or `paused()` is in flight no further poll is sent, so none races the
 * session change of the login.
 */
export function useLoginPoll(statusUrl: string | null, paused: () => boolean = () => false): boolean {
    const [completing, setCompleting] = useState(false);
    const busy = useRef(false);
    const isPaused = useRef(paused);
    isPaused.current = paused;

    useEffect(() => {
        if (statusUrl === null) return;
        const poll = window.setInterval(async () => {
            if (busy.current || isPaused.current()) return;
            const response = await fetch(statusUrl, { headers: { Accept: 'application/json' } });
            if (!response.ok) return;
            const { url } = (await response.json()) as { url: string | null };
            if (url) {
                busy.current = true;
                setCompleting(true);
                window.location.href = url;
            }
        }, 4000);

        return () => window.clearInterval(poll);
    }, [statusUrl]);

    return completing;
}
