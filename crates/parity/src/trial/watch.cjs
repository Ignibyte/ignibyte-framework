// Tells the tool of each command of the app's a step runs. What the step is given back is
// what it was: the same call, with the same words, input and answer.
'use strict';
const child = require('node:child_process');
const fs = require('node:fs');
const { syncBuiltinESMExports } = require('node:module');
const events = process.env.PARITY_COMMANDS;
const binary = process.env.SCENARIO_BINARY;
if (!events || !binary) {
    throw new Error('PARITY_COMMANDS and SCENARIO_BINARY say what to watch');
}
/** Writes `one` to the pipe, which is there or nothing is: no file is ever made for it. */
const tell = (one) => {
    const pipe = fs.openSync(events, fs.constants.O_WRONLY);
    fs.writeFileSync(pipe, `${JSON.stringify(one)}\n`);
    fs.closeSync(pipe);
};
const own = child.spawnSync;
child.spawnSync = function spawnSync(file, ...given) {
    const began = performance.now();
    const ran = own.call(this, file, ...given);
    if (file === binary) {
        const [words, options] = Array.isArray(given[0]) ? given : [[], given[0]];
        const one = {
            event: 'command',
            words,
            input: Buffer.byteLength(options?.input ?? ''),
            exit: ran.status,
            ms: performance.now() - began,
            out: String(ran.stdout ?? ''),
            err: String(ran.stderr ?? ''),
        };
        tell(one);
    }
    return ran;
};
syncBuiltinESMExports();
