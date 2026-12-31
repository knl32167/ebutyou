package com.caygao.ebutyou.net;

import java.io.IOException;
import java.util.Map;

/**
 * Transport interface shared by JVM tests, LocalRangeProxy, and Android runtime.
 */
public interface HttpTransport {
    HttpResponseData openStream(
            String method,
            String url,
            Map<String, String> headers,
            byte[] body,
            int timeoutMs) throws IOException;
}
