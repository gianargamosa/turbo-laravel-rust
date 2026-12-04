import { expect, it, vi } from 'vitest';

import { connectEcho } from '../index.js';

vi.mock('@hotwired/turbo', () => ({
    connectStreamSource: vi.fn(),
    disconnectStreamSource: vi.fn(),
}));

it('reports a source that fails to subscribe without stopping the rest', () => {
    const failure = new Error('Echo is misconfigured');
    const echo = {
        socketId: () => '123.456',
        private: vi.fn((channel) => {
            if (channel === 'broken') throw failure;

            return { listen: vi.fn() };
        }),
    };
    const reported = vi.fn();
    vi.stubGlobal('reportError', reported);

    document.body.innerHTML = `
        <turbo-echo-stream-source channel="broken"></turbo-echo-stream-source>
        <turbo-echo-stream-source channel="users.1.chats"></turbo-echo-stream-source>
    `;

    expect(() => connectEcho(echo)).not.toThrow();
    expect(reported).toHaveBeenCalledExactlyOnceWith(failure);
    expect(echo.private).toHaveBeenCalledWith('users.1.chats');

    const detail = { fetchOptions: { headers: {} } };
    dispatchEvent(new CustomEvent('turbo:before-fetch-request', { detail }));

    expect(detail.fetchOptions.headers['X-Socket-ID']).toBe('123.456');
});
