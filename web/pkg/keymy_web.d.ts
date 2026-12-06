/* tslint:disable */
/* eslint-disable */

/**
 * Stateful WASM engine instance exposed to JavaScript (`KeyMy.init()`).
 */
export class KeyMyWasm {
    free(): void;
    [Symbol.dispose](): void;
    activeLayout(): string;
    backspace(): any;
    static bijoyToUnicode(text: string): string;
    commit(): string;
    currentPreedit(): string;
    getActiveLayoutMap(): any;
    getStats(): any;
    getSuggestions(partial: string): string[];
    constructor();
    static privacyManifest(): any;
    processKey(key: string, shift: boolean, ctrl: boolean, alt: boolean): any;
    reset(): void;
    selectSuggestion(word: string): string;
    setAsciiDigits(enabled: boolean): void;
    setAutocorrectEnabled(enabled: boolean): void;
    setBijoyAnsiMode(enabled: boolean): void;
    setEnglishPassthrough(enabled: boolean): void;
    spellCheck(text: string, max_suggestions: number): any;
    switchLayout(layout_id: string): void;
    static unicodeToBijoy(text: string): string;
}

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly __wbg_keymywasm_free: (a: number, b: number) => void;
    readonly keymywasm_activeLayout: (a: number) => [number, number];
    readonly keymywasm_backspace: (a: number) => any;
    readonly keymywasm_bijoyToUnicode: (a: number, b: number) => [number, number];
    readonly keymywasm_commit: (a: number) => [number, number];
    readonly keymywasm_currentPreedit: (a: number) => [number, number];
    readonly keymywasm_getActiveLayoutMap: (a: number) => any;
    readonly keymywasm_getStats: (a: number) => any;
    readonly keymywasm_getSuggestions: (a: number, b: number, c: number) => [number, number];
    readonly keymywasm_new: () => [number, number, number];
    readonly keymywasm_privacyManifest: () => any;
    readonly keymywasm_processKey: (a: number, b: number, c: number, d: number, e: number, f: number) => any;
    readonly keymywasm_reset: (a: number) => void;
    readonly keymywasm_selectSuggestion: (a: number, b: number, c: number) => [number, number];
    readonly keymywasm_setAsciiDigits: (a: number, b: number) => void;
    readonly keymywasm_setAutocorrectEnabled: (a: number, b: number) => void;
    readonly keymywasm_setBijoyAnsiMode: (a: number, b: number) => void;
    readonly keymywasm_setEnglishPassthrough: (a: number, b: number) => void;
    readonly keymywasm_spellCheck: (a: number, b: number, c: number, d: number) => any;
    readonly keymywasm_switchLayout: (a: number, b: number, c: number) => [number, number];
    readonly keymywasm_unicodeToBijoy: (a: number, b: number) => [number, number];
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __wbindgen_free: (a: number, b: number, c: number) => void;
    readonly __wbindgen_malloc: (a: number, b: number) => number;
    readonly __wbindgen_realloc: (a: number, b: number, c: number, d: number) => number;
    readonly __externref_drop_slice: (a: number, b: number) => void;
    readonly __externref_table_dealloc: (a: number) => void;
    readonly __wbindgen_start: () => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Instantiates the given `module`, which can either be bytes or
 * a precompiled `WebAssembly.Module`.
 *
 * @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
 *
 * @returns {InitOutput}
 */
export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;

/**
 * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
 * for everything else, calls `WebAssembly.instantiate` directly.
 *
 * @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
 *
 * @returns {Promise<InitOutput>}
 */
export default function __wbg_init (module_or_path?: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;
