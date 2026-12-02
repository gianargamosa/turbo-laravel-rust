import { describe, expect, it, vi } from 'vitest';
import { connectStreamSource, disconnectStreamSource } from '@hotwired/turbo';

import '../index.js';

vi.mock('@hotwired/turbo', () => ({
    connectStreamSource: vi.fn(),
    disconnectStreamSource: vi.fn(),
}));

describe('without Echo', () => {
    it('still connects stream sources to Turbo', () => {
        const element = document.createElement('turbo-echo-stream-source');
        element.setAttribute('channel', 'posts');

        expect(() => {
            document.body.append(element);
            element.remove();
        }).not.toThrow();

        expect(connectStreamSource).toHaveBeenCalledWith(element);
        expect(disconnectStreamSource).toHaveBeenCalledWith(element);
    });

    it('sends no socket id', () => {
        const detail = { fetchOptions: { headers: {} } };

        dispatchEvent(new CustomEvent('turbo:before-fetch-request', { detail }));

        expect(detail.fetchOptions.headers).toEqual({});
    });
});
