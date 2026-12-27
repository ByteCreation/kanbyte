interface Props {
    error: {
        status: number;
        message: string;
    };
}

export default function Error({ error }: Props) {
    return (
        <>
            {/* The error page's chrome rides the zinc base + token system
                (establish-design-system D1/D2): the former hardcoded hex
                (#1b1b18 / #706f6c) becomes the zinc scale with an explicit
                dark pair — the page is no longer light-only. */}
            <div className="flex min-h-screen items-center justify-center bg-white px-6 text-zinc-900 dark:bg-zinc-950 dark:text-zinc-100">
                <main className="flex items-center gap-4 text-zinc-500 dark:text-zinc-400">
                    <span className="border-r border-zinc-900/10 pr-4 text-lg font-medium text-zinc-900 dark:border-zinc-100/10">
                        {error.status}
                    </span>
                    <p className="text-sm">{error.message}</p>
                </main>
            </div>
        </>
    );
}
