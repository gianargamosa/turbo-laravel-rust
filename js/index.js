import { connectStreamSource, disconnectStreamSource } from '@hotwired/turbo';

const BROADCAST_EVENT = '.turbo-stream';

let echo = null;

/**
 * Connect Turbo to Laravel Echo: `<turbo-echo-stream-source>` elements subscribe through it, and
 * Turbo requests carry `X-Socket-ID` so `broadcast_to_others` skips the tab that made them.
 *
 * Create Echo with `withoutInterceptors: true`. Echo's built-in Turbo interceptor sends the
 * header as "undefined" before the socket connects, which the server rejects.
 */
export function connectEcho(instance) {
    if (!instance || echo) return;

    echo = instance;

    addEventListener('turbo:before-fetch-request', (event) => {
        const socketId = echo.socketId();

        if (socketId) {
            event.detail.fetchOptions.headers['X-Socket-ID'] = socketId;
        }
    });

    // Importing this module defines the element, so the sources on a freshly loaded page connected
    // before Echo was here. A failure is reported, as it would be from `connectedCallback`, rather
    // than thrown into the app's setup...
    for (const source of document.querySelectorAll('turbo-echo-stream-source')) {
        try {
            source.listen();
        } catch (error) {
            (globalThis.reportError ?? console.error)(error);
        }
    }
}

/**
 * Receives `TurboStream` broadcasts on an Echo channel and hands them to Turbo.
 *
 *     <turbo-echo-stream-source channel="posts.1" type="private"></turbo-echo-stream-source>
 *
 * `type` is `private` (the default), `public`, or `presence`.
 */
export class TurboEchoStreamSourceElement extends HTMLElement {
    connectedCallback() {
        connectStreamSource(this);
        this.listen();
    }

    disconnectedCallback() {
        disconnectStreamSource(this);

        if (this.subscription) {
            echo.leave(this.channel);
            this.subscription = null;
        }
    }

    listen() {
        if (this.subscription || !this.isConnected) return;

        this.subscription = this.subscribe()?.listen(BROADCAST_EVENT, ({ message }) => {
            this.dispatchEvent(new MessageEvent('message', { data: message }));
        });
    }

    subscribe() {
        if (!echo) return null;

        switch (this.type) {
            case 'presence':
                return echo.join(this.channel);
            case 'public':
                return echo.channel(this.channel);
            default:
                return echo.private(this.channel);
        }
    }

    get channel() {
        return this.getAttribute('channel');
    }

    get type() {
        return this.getAttribute('type') ?? 'private';
    }
}

if (customElements.get('turbo-echo-stream-source') === undefined) {
    customElements.define('turbo-echo-stream-source', TurboEchoStreamSourceElement);
}
