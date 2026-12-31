// Tells the tool of each case as it goes, and holds the runner at the end of each until the
// tool has read what the case left. It stands beside the frozen config and changes no case.
'use strict';
const fs = require('node:fs');
const path = require('node:path');
const events = process.env.PARITY_EVENTS;
const folder = process.env.PARITY_GO;
if (!events || !folder) {
    throw new Error('PARITY_EVENTS and PARITY_GO say where the tool listens');
}
/** How long the tool has to read what a case left, in milliseconds. */
const PATIENCE = 60_000;
/** Writes `one` to the pipe, which is there or nothing is: no file is ever made for it. */
const tell = (one) => {
    const pipe = fs.openSync(events, fs.constants.O_WRONLY);
    fs.writeFileSync(pipe, `${JSON.stringify(one)}\n`);
    fs.closeSync(pipe);
};
const cell = new Int32Array(new SharedArrayBuffer(4));
const file = (test) => test.titlePath()[2];
/** The step of the case that `step` is in. */
const within = (step) => {
    for (let one = step; one; one = one.parent) {
        if (one.category === 'test.step') {
            return one.title;
        }
    }
    return null;
};
let ended = 0;
module.exports = class {
    printsToStdio() {
        return false;
    }
    onBegin(config, suite) {
        const tests = suite.allTests().map((test) => ({ file: file(test), title: test.title }));
        const { workers, projects } = config;
        const [{ retries, timeout }] = projects;
        tell({ event: 'list', projects: projects.length, workers, retries, timeout, tests });
    }
    onTestBegin(test, result) {
        tell({ event: 'begun', file: file(test), retry: result.retry });
    }
    onStepBegin(test, result, step) {
        if (step.category === 'test.step') {
            tell({ event: 'step', name: step.title });
        }
    }
    onStepEnd(test, result, step) {
        if (step.category === 'test.step') {
            tell({ event: 'stepped', name: step.title, ms: step.duration, held: !step.error });
        } else if (step.category === 'expect') {
            tell({ event: 'assertion', step: within(step), said: step.title, held: !step.error });
        }
    }
    onTestEnd(test, result) {
        tell({
            event: 'ended',
            file: file(test),
            status: result.status,
            retry: result.retry,
            ms: result.duration,
            errors: result.errors.map((one) => one.message ?? one.value ?? ''),
            notes: test.annotations.map((one) => `${one.type}: ${one.description ?? ''}`),
            left: result.attachments.filter((one) => one.path).map((one) => one.path),
        });
        ended += 1;
        const go = path.join(folder, String(ended));
        for (let waited = 0; !fs.existsSync(go); waited += 20) {
            if (waited > PATIENCE) {
                tell({ event: 'unheld' });
                return;
            }
            Atomics.wait(cell, 0, 0, 20);
        }
    }
    onError(error) {
        tell({ event: 'error', said: error.message ?? error.value ?? '' });
    }
    onEnd(result) {
        tell({ event: 'over', status: result.status });
    }
};
