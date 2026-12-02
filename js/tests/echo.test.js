import { beforeEach, describe, expect, it, vi } from 'vitest';
import { connectStreamSource, disconnectStreamSource } from '@hotwired/turbo';

import { connectEcho } from '../index.js';

vi.mock('@hotwired/turbo', () => ({
    connectStreamSource: vi.fn(),
    disconnectStreamSource: vi.fn(),
}));

const listeners = new Map();

const channel = () => ({
    listen: vi.fn((event, callback) => {
        listeners.set(event, callback);
        return channel();
    }),
});

const echo = {
    socketId: vi.fn(),
    private: vi.fn(channel),
    channel: vi.fn(channel),
    join: vi.fn(channel),
    leave: vi.fn(),
};

connectEcho(echo);

function sendTurboRequest() {
    const detail = { fetchOptions: { headers: {} } };

    dispatchEvent(new CustomEvent('turbo:before-fetch-request', { detail }));

    return detail.fetchOptions.headers;
}

function streamSource(attributes) {
    const element = document.createElement('turbo-echo-stream-source');

    for (const [name, value] of Object.entries(attributes)) {
        element.setAttribute(name, value);
    }

    document.body.append(element);

    return element;
}

beforeEach(() => {
    vi.clearAllMocks();
    listeners.clear();
    document.body.innerHTML = '';
});

describe('connectEcho', () => {
    it('sends the socket id on Turbo requests', () => {
        echo.socketId.mockReturnValue('123.456');

        expect(sendTurboRequest()).toEqual({ 'X-Socket-ID': '123.456' });
    });

    it('sends no socket id before the socket connects', () => {
        echo.socketId.mockReturnValue(undefined);

        expect(sendTurboRequest()).toEqual({});
    });

    it('keeps the first Echo instance', () => {
        const other = { ...echo, socketId: vi.fn(() => 'other') };
        echo.socketId.mockReturnValue('first');

        connectEcho(other);
        connectEcho(null);

        expect(sendTurboRequest()).toEqual({ 'X-Socket-ID': 'first' });
        expect(other.socketId).not.toHaveBeenCalled();
    });
});

describe('<turbo-echo-stream-source>', () => {
    it('subscribes to a private channel by default', () => {
        const element = streamSource({ channel: 'posts.1' });

        expect(echo.private).toHaveBeenCalledWith('posts.1');
        expect(connectStreamSource).toHaveBeenCalledWith(element);
        expect(listeners.has('.turbo-stream')).toBe(true);
    });

    it('subscribes to public and presence channels', () => {
        streamSource({ channel: 'posts', type: 'public' });
        streamSource({ channel: 'rooms.1', type: 'presence' });

        expect(echo.channel).toHaveBeenCalledWith('posts');
        expect(echo.join).toHaveBeenCalledWith('rooms.1');
        expect(echo.private).not.toHaveBeenCalled();
    });

    it('hands broadcast streams to Turbo as message events', () => {
        const element = streamSource({ channel: 'posts.1' });
        const received = [];
        element.addEventListener('message', (event) => received.push(event.data));

        listeners.get('.turbo-stream')({ message: '<turbo-stream action="remove" target="comment_1"></turbo-stream>' });

        expect(received).toEqual(['<turbo-stream action="remove" target="comment_1"></turbo-stream>']);
    });

    it('leaves the channel when removed from the page', () => {
        const element = streamSource({ channel: 'posts.1' });

        element.remove();

        expect(disconnectStreamSource).toHaveBeenCalledWith(element);
        expect(echo.leave).toHaveBeenCalledWith('posts.1');
    });

    it('subscribes again when it returns to the page', () => {
        const element = streamSource({ channel: 'posts.1' });

        element.remove();
        document.body.append(element);

        expect(echo.private).toHaveBeenCalledTimes(2);
        expect(connectStreamSource).toHaveBeenCalledTimes(2);
    });
});
