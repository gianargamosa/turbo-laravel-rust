import { expect, it, vi } from 'vitest';

import { connectEcho } from '../index.js';

vi.mock('@hotwired/turbo', () => ({
    connectStreamSource: vi.fn(),
    disconnectStreamSource: vi.fn(),
}));

const channel = () => ({ listen: vi.fn(channel) });

const echo = {
    socketId: vi.fn(),
    private: vi.fn(channel),
    channel: vi.fn(channel),
    join: vi.fn(channel),
    leave: vi.fn(),
};

it('subscribes the sources a page loaded with before Echo was connected', () => {
    document.body.innerHTML = `
        <turbo-echo-stream-source channel="users.1.chats"></turbo-echo-stream-source>
        <turbo-echo-stream-source channel="posts" type="public"></turbo-echo-stream-source>
    `;

    connectEcho(echo);

    expect(echo.private).toHaveBeenCalledExactlyOnceWith('users.1.chats');
    expect(echo.channel).toHaveBeenCalledExactlyOnceWith('posts');

    document.querySelector('[channel="posts"]').listen();

    expect(echo.channel).toHaveBeenCalledOnce();
});
