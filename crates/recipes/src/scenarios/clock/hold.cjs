// Holds a run of scenarios that move the clock. `ignibyte` becomes this program, so it has
// the process id the run was started with, and starts `ignibyte` again in a group of its own.
// Asked to stop, it interrupts that whole group, as Ctrl+C at a terminal does, and ends only
// once nothing of it is left: Playwright has then stopped the server it started.
'use strict';

const { spawn } = require('node:child_process');

/** How long the group has to end once it was interrupted, in milliseconds. */
const PATIENCE = 30_000;

/** How often it is looked for meanwhile. */
const PAUSE = 25;

const [program, ...given] = process.argv.slice(1);
let child;
let asked;

/** Sends `signal` to the group, or 0 to look for it, and says whether it is there. */
function tell(signal) {
    try {
        process.kill(-child.pid, signal);
        return true;
    } catch {
        return false;
    }
}

/** Ends as `signal` ends a program, so that who started the run sees it was stopped. */
function end(signal) {
    process.removeAllListeners(signal);
    process.kill(process.pid, signal);
}

/** Waits until the group is gone, then ends. */
function leave(until) {
    if (!tell(0)) {
        end(asked);
    } else if (Date.now() < until) {
        setTimeout(leave, PAUSE, until);
    } else {
        console.error(`the scenarios did not stop in ${PATIENCE} ms, and were killed`);
        tell('SIGKILL');
        end(asked);
    }
}

for (const signal of ['SIGINT', 'SIGTERM', 'SIGHUP']) {
    process.on(signal, () => {
        // Once: a second interrupt has Playwright leave its server behind.
        if (asked || !child?.pid) {
            return;
        }
        asked = signal;
        // An interrupt, whichever was sent: Playwright cleans up after no other.
        tell('SIGINT');
        leave(Date.now() + PATIENCE);
    });
}

child = spawn(program, given, {
    detached: true,
    stdio: 'inherit',
    env: { ...process.env, SCENARIO_HOLDER: String(process.pid) },
});
child.on('error', (error) => {
    console.error(`the scenarios cannot be started: ${error.message}`);
    process.exitCode = 1;
});
child.on('exit', (code, signal) => {
    if (asked) {
        return;
    }
    if (signal) {
        end(signal);
    } else {
        process.exitCode = code;
    }
});
