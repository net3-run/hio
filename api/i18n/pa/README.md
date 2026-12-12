# hio_api

hio ਥ੍ਰੈੱਡ-ਲੋਕਲ ਅਸਿੰਕਰੋਨਸ ਰਨਟਾਈਮ ਅਤੇ [icode](https://atomgit.com/i18n-site/rs/tree/main/icode) ਕਾਲਮ-ਆਧਾਰਿਤ ਬਾਈਨਰੀ ਐਨਕੋਡਿੰਗ/ਡੀਕੋਡਿੰਗ ’ਤੇ ਆਧਾਰਿਤ ਇੱਕੀਕ੍ਰਿਤ HTTP (HTTP/1.1, HTTP/2, HTTP/3), ਡਾਇਨਾਮਿਕ ਸਰਟੀਫਿਕੇਟ ਕੈਸ਼ ਅਤੇ ਸਟ੍ਰੀਮਿੰਗ ਬੈਚ ਪ੍ਰੋਸੈਸਿੰਗ ਫਰੇਮਵਰਕ।

RPC ਰਿਕਵੈਸਟਾਂ ਲਈ ਇਕਸਾਰਤਾ ਨਾਲ PUT ਵਰਤਿਆ ਜਾਂਦਾ ਹੈ; ਇਨਪੁੱਟ, ਆਉਟਪੁੱਟ ਅਤੇ ਬਿਜ਼ਨੈੱਸ ਐਰਰ ਸਾਰੇ icode ਨਾਲ ਐਨਕੋਡ ਹੁੰਦੇ ਹਨ। ਇੱਕੋ ਰਿਕਵੈਸਟ ਕਈ ਕੰਕਰੰਟ ਕਾਲਾਂ ਅਤੇ ਸਰਵਰ-ਸਾਈਡ ਸਟ੍ਰੀਮਿੰਗ ਪੁਸ਼ ਨੂੰ ਸਪੋਰਟ ਕਰਦੀ ਹੈ, ਜਦਕਿ ਸਿਰਫ਼ ਕਨਵੈਨਸ਼ਨਾਂ ’ਤੇ ਆਧਾਰਿਤ ਜ਼ੀਰੋ-ਮੈਕ੍ਰੋ ਸਕੈਨਿੰਗ ਰਾਹੀਂ ਇੰਕ੍ਰੀਮੈਂਟਲ ਐਨਿਊਮਰੇਸ਼ਨ ਅਤੇ ਬ੍ਰਾਊਜ਼ਰ-ਸਾਈਡ ਕਾਲ ਮੋਡੀਊਲ ਆਪਣੇ ਆਪ ਬਣਾਏ ਜਾਂਦੇ ਹਨ।

## ਡਿਜ਼ਾਈਨ ਟੀਚੇ

- ਕਈ ਪ੍ਰੋਟੋਕੋਲਾਂ ਵਾਲੇ ਸਰਵਰ ਨੂੰ ਇਕਸਾਰ ਬਣਾਉਣਾ: ਡਿਫਾਲਟ ਤੌਰ ’ਤੇ HTTP/1.1 ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ; ਫੀਚਰਾਂ ਅਨੁਸਾਰ TLS, HTTP/2 ਅਤੇ ਪੂਰੀ ਤਰ੍ਹਾਂ ਆਪਣਾ ਤਿਆਰ ਕੀਤਾ QUIC ਅਤੇ HTTP/3 ਚਾਲੂ ਕਰਦਾ ਹੈ, ਅਤੇ ਬਾਹਰੀ ਪੱਖ ਨੂੰ ਇੱਕੋ ਜਿਹਾ ਰੂਟਿੰਗ ਅਤੇ ਸਟ੍ਰੀਮਿੰਗ ਰਿਸਪਾਂਸ ਐਬਸਟ੍ਰੈਕਸ਼ਨ ਉਪਲਬਧ ਕਰਵਾਉਂਦਾ ਹੈ।
- ਥ੍ਰੈੱਡ-ਲੋਕਲ ਜ਼ੀਰੋ-ਲੌਕ ਆਰਕੀਟੈਕਚਰ: hio ਦੇ ਹਰ ਕੋਰ ਲਈ ਵਿਸ਼ੇਸ਼ ਇਵੈਂਟ ਲੂਪ ਮਾਡਲ ਨੂੰ ਜਾਰੀ ਰੱਖਦਾ ਹੈ; ਹੌਟ ਪਾਥ ਵਿੱਚ ਕਰਾਸ-ਕੋਰ ਲੌਕ, ਐਟੌਮਿਕ ਓਪਰੇਸ਼ਨਾਂ ਅਤੇ ਡਾਇਨਾਮਿਕ ਡਿਸਪੈਚ ਬਾਕਸਿੰਗ ਨਹੀਂ ਲਿਆਂਦੀਆਂ ਜਾਂਦੀਆਂ, ਅਤੇ ਮਿਡਲਵੇਅਰ ਚੇਨ ਕੰਪਾਈਲ ਸਮੇਂ ਸਿੰਗਲ-ਸਟੇਟ ਬਣਾ ਦਿੱਤੀ ਜਾਂਦੀ ਹੈ।
- ਗਰੁੱਪ ਬੈਚ ਪ੍ਰੋਸੈਸਿੰਗ ਅਤੇ ਮਲਟੀਪਲੈਕਸ ਸਟ੍ਰੀਮਿੰਗ: ਰੂਟ ’ਤੇ ਵੱਖਰੇ ਮਿਡਲਵੇਅਰ ਲਗਾਉਣ ਦਾ ਸਮਰਥਨ ਕਰਦਾ ਹੈ। ਇੱਕੋ ਰੂਟ ਦੀਆਂ ਕੰਕਰੰਟ ਕਾਲਾਂ ਨੂੰ ਇੱਕੋ PUT ਵਿੱਚ ਪੈਕ ਕਰਕੇ ਭੇਜਿਆ ਜਾਂਦਾ ਹੈ; ਸਰਵਰ ਉਨ੍ਹਾਂ ਨੂੰ ਕੰਕਰੰਟ ਢੰਗ ਨਾਲ ਨਿਭਾਉਂਦਾ ਹੈ ਅਤੇ ਪੂਰਾ ਹੋਣ ਦੇ ਕ੍ਰਮ ਅਨੁਸਾਰ ਸਪਸ਼ਟ ਫ੍ਰੇਮ-ਵਿਭਾਜਨ ਰਾਹੀਂ ਵਾਪਸ ਸਟ੍ਰੀਮ ਕਰਦਾ ਹੈ। ਇਸ ਦੇ ਨਾਲ ਹੀ ਇੱਕੋ ਕਾਲ ਲਈ ਸਰਵਰ-ਸਾਈਡ ਨਿਰੰਤਰ ਪੁਸ਼ ਵੀ ਸਪੋਰਟ ਕੀਤਾ ਜਾਂਦਾ ਹੈ।
- ਰਾਈਟ-ਹੈਡਰ ਬੈਰੀਅਰ ਮਕੈਨਿਜ਼ਮ: ਕੋਡ ਜਨਰੇਟਰ ਕੰਪਾਈਲ ਸਮੇਂ ਇੰਟਰਫੇਸ ਸਿਗਨੇਚਰ ਵਿੱਚ SetCookie ਜਾਂ SetHeader ਦੀ ਜਾਂਚ ਕਰਕੇ RpcHandler::writes_head ਬਣਾਉਂਦਾ ਹੈ। ਸਰਵਰ ਸਾਰੇ ਹੈਡਰ ਲਿਖਣ ਵਾਲੇ ਕਾਲ ਪੂਰੇ ਹੋਣ ਤੱਕ ਰਿਸਪਾਂਸ ਹੈਡਰ ਭੇਜਣਾ ਮੁਲਤਵੀ ਰੱਖਦਾ ਹੈ; ਸਭ ਕੁਝ ਤਿਆਰ ਹੋਣ ਮਗਰੋਂ ਹੈਡਰ ਨੂੰ ਇਕੱਠਾ ਭੇਜ ਕੇ ਸਟ੍ਰੀਮਿੰਗ ਆਉਟਪੁੱਟ ਫਿਰ ਤੋਂ ਸ਼ੁਰੂ ਕਰਦਾ ਹੈ।
- ਸਿੰਗਲ-ਕੋਰ ਜ਼ੀਰੋ-ਲੌਕ ਡਾਇਨਾਮਿਕ ਸਰਟੀਫਿਕੇਟ ਕੈਸ਼: SNI ਅਨੁਸਾਰ ਲੋੜ ਪੈਣ ’ਤੇ ਸਰਟੀਫਿਕੇਟ ਲੋਡ ਕਰਦਾ ਅਤੇ ਕੰਕਰੰਟ ਰਿਕਵੈਸਟਾਂ ਨੂੰ ਮਰਜ ਕਰਦਾ ਹੈ; ਵਾਈਲਡਕਾਰਡ ਸਾਂਝ ਅਤੇ ਐਕਸਪਾਇਰੀ ਕਾਲਬੈਕ ਨੂੰ ਸਪੋਰਟ ਕਰਦਾ ਹੈ। ਇੱਕੋ ਕੈਸ਼ ਇੰਸਟਾਂਸ ALPN ਅਨੁਸਾਰ TCP ਅਤੇ QUIC ਦੋਵਾਂ ਲਈ ਵੱਖਰੇ ਸਰਵਰ ਕਨਫਿਗਰੇਸ਼ਨ ਆਉਟਪੁੱਟ ਕਰਦਾ ਹੈ।
- ਸਿਰਫ਼ ਕਨਵੈਨਸ਼ਨਾਂ ’ਤੇ ਆਧਾਰਿਤ ਜ਼ੀਰੋ-ਮੈਕ੍ਰੋ ਕੋਡ ਜਨਰੇਸ਼ਨ: Rust ਸਿੰਟੈਕਸ ਰਾਹੀਂ ਕਨਵੈਨਸ਼ਨ-ਨਿਰਧਾਰਤ ਡਾਇਰੈਕਟਰੀਆਂ ਅਤੇ ਪਬਲਿਕ ਅਸਿੰਕਰੋਨਸ ਫੰਕਸ਼ਨਾਂ ਨੂੰ ਸਕੈਨ ਕਰਦਾ ਹੈ; ਨੰਬਰ ਦੁਬਾਰਾ ਵਰਤੇ ਨਾ ਜਾਣ ਵਾਲੇ ਫੰਕਸ਼ਨ ਐਨਿਊਮਰੇਸ਼ਨ ਅਤੇ ਡਿਸਪੈਚਰ ਨੂੰ ਇੰਕ੍ਰੀਮੈਂਟਲ ਢੰਗ ਨਾਲ ਬਣਾਈ ਰੱਖਦਾ ਹੈ, ਅਤੇ [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) ਨਾਲ ਮੇਲ ਖਾਂਦੇ JS ਮੋਡੀਊਲ ਅਤੇ ਪੂਰੇ ਟਾਈਪ ਡਿਕਲੇਰੇਸ਼ਨ ਲੋੜ ਅਨੁਸਾਰ ਟ੍ਰੀ-ਸ਼ੇਕ ਕਰਕੇ ਬਣਾਉਂਦਾ ਹੈ।
- ਬਿਨਾਂ ਅਹਿਸਾਸ ਆਪਣੇ ਆਪ ਬੈਚਿੰਗ ਅਤੇ ਕੈਪਚਾ ਰੀਟ੍ਰਾਈ: ਬ੍ਰਾਊਜ਼ਰ ਰਨਟਾਈਮ ਰੂਟ ਅਨੁਸਾਰ ਮਾਈਕਰੋਟਾਸਕ ਨਿਭਾ ਕੇ ਆਪਣੇ ਆਪ ਬੈਚ ਬਣਾਉਂਦਾ ਹੈ; ਸਰਵਰ-ਸਾਈਡ ਸਟ੍ਰੀਮਿੰਗ ਕਾਲਾਂ ਵੱਖਰੇ ਤੌਰ ’ਤੇ ਭੇਜੀਆਂ ਜਾਂਦੀਆਂ ਹਨ ਅਤੇ ਕੈਂਸਲ ਕੀਤੀਆਂ ਜਾ ਸਕਦੀਆਂ ਹਨ। ਕੈਪਚਾ ਸਟੇਟਸ ਕੋਡ ਆਉਣ ’ਤੇ ਪੌਪਅੱਪ ਨੂੰ ਮਰਜ ਨਹੀਂ ਕੀਤਾ ਜਾਂਦਾ; ਹਰ ਕਾਲ ਨੂੰ ਵੱਖਰੇ ਤੌਰ ’ਤੇ ਮੁੜ ਭੇਜਿਆ ਜਾਂਦਾ ਹੈ ਅਤੇ ਰਿਕਵੈਸਟ ਹੈਡਰ ਰਾਹੀਂ ਕ੍ਰੈਡੈਂਸ਼ਲ ਵਾਪਸ ਭੇਜੇ ਜਾਂਦੇ ਹਨ।
- ਜ਼ੀਰੋ-ਇੰਟਰਪਟ ਰੀਸਟਾਰਟ ਅਤੇ ਸੁਚਾਰੂ ਸ਼ਟਡਾਊਨ: ShutdownFlag ਸਿਗਨਲ ਨਾਲ ਸ਼ਟਡਾਊਨ ਦੌਰਾਨ ਕਤਾਰ ਖਾਲੀ ਕਰਨ ਦੀ ਸੁਵਿਧਾ ਜੋੜੀ ਗਈ ਹੈ। Linux ਲਈ systemd ਨਾਲ ਮੇਲ ਖਾਂਦਾ ਜ਼ੀਰੋ-ਪੈਕੇਟ-ਲੌਸ ਹੌਟ-ਰੀਸਟਾਰਟ ਪ੍ਰੋਸੈਸ ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ, ਜਿਸ ਵਿੱਚ TCP ਮਾਈਗ੍ਰੇਸ਼ਨ ਅਤੇ DCID-ਆਧਾਰਿਤ QUIC ਕਰਨਲ ਰੂਟਿੰਗ ਸ਼ਾਮਲ ਹੈ।

## ਮੋਡੀਊਲ ਵੰਡ

api ਡਾਇਰੈਕਟਰੀ ਵਿੱਚ ਸਿਰਫ਼ ਉੱਪਰਲੇ ਪੱਧਰ ਦੇ RPC ਸੂਟ ਰੱਖੇ ਜਾਂਦੇ ਹਨ:

- api/core（hio_api_core）: icode ’ਤੇ ਆਧਾਰਿਤ ਸਟ੍ਰੀਮਿੰਗ ਬੈਚ ਪ੍ਰੋਸੈਸਿੰਗ ਕੋਰ; ਇਹ ਸਪਸ਼ਟ ਰਿਸਪਾਂਸ ਫ੍ਰੇਮ-ਵਿਭਾਜਨ, State ਸਟੇਟਸ ਕੋਡ, Ctx ਰਿਕਵੈਸਟ ਕੰਟੈਕਸਟ ਅਤੇ ਪ੍ਰਾਪਰਟੀ ਰੀਡਿੰਗ, ਇੱਕੋ ਬੈਚ ਦੇ ਐਕਸਟ੍ਰੈਕਟਰ ਕੈਸ਼, RpcHandler::writes_head ਰਾਈਟ-ਹੈਡਰ ਬੈਰੀਅਰ ਅਤੇ StreamTx ਨੂੰ ਪਰਿਭਾਸ਼ਿਤ ਕਰਦਾ ਹੈ।
- api/cookie（hio_api_cookie）: ਡਿਵਾਈਸ Cookie ਮਿਡਲਵੇਅਰ ਅਤੇ DeviceId ਐਕਸਟ੍ਰੈਕਟਰ; ਇੱਕੋ i Cookie ਵਿੱਚ ਨਿਸ਼ਚਿਤ-ਲੰਬਾਈ ਵਾਲੀ ਪਛਾਣਕਰਤਾ ਅਤੇ ਜਾਰੀ ਕਰਨ ਦੀ ਤਾਰੀਖ਼ ਹੁੰਦੀ ਹੈ।
- api/captcha（hio_api_captcha）: ਕੈਪਚਾ ਰੀਟ੍ਰਾਈ ਕ੍ਰੈਡੈਂਸ਼ਲ ਐਕਸਟ੍ਰੈਕਟਰ; c ਹੈਡਰ ਵਿੱਚ ਮੌਜੂਦ ਬਿਨਾਂ ਪੈਡਿੰਗ ਵਾਲੇ base64url ਨੂੰ ਡੀਕੋਡ ਕਰਦਾ ਹੈ।
- api/gen（hio_api_gen / hio-api-gen）: Rust ਸਿੰਟੈਕਸ ਸਕੈਨਿੰਗ ਅਤੇ ਕੋਡ ਜਨਰੇਸ਼ਨ ਕਮਾਂਡ-ਲਾਈਨ ਟੂਲ; clap_args ਰਾਹੀਂ ਪੈਰਾਮੀਟਰ ਪਾਰਸ ਕਰਦਾ ਹੈ ਅਤੇ ਇੰਕ੍ਰੀਮੈਂਟਲ ਤੇ ਸਥਿਰ Func ਐਨਿਊਮਰੇਸ਼ਨ, ਸਰਵਰ-ਸਾਈਡ ਡਿਸਪੈਚਰ, ਫਰੰਟਐਂਡ ਐਨਕੋਡਿੰਗ/ਡੀਕੋਡਿੰਗ ਮੋਡੀਊਲ ਅਤੇ ਟਾਈਪ ਡਿਕਲੇਰੇਸ਼ਨ ਤਿਆਰ ਕਰਦਾ ਹੈ।
- api/js: ਬ੍ਰਾਊਜ਼ਰ-ਸਾਈਡ ਰਨਟਾਈਮ _.js; ਮਾਈਕਰੋਟਾਸਕ ਆਟੋ-ਬੈਚਿੰਗ ਕਤਾਰ, ਸਟ੍ਰੀਮਿੰਗ ਫ੍ਰੇਮ-ਵਿਭਾਜਨ ਪਾਰਸਿੰਗ, ਕੈਪਚਾ ਦੀ ਵੱਖਰੀ ਰੀਟ੍ਰਾਈ ਅਤੇ ਸਟੇਟਸ ਕੋਡ ਹੁੱਕ ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ।

## ਬੈਕਐਂਡ ਈਰਗੋਨੋਮਿਕਸ

### ਸਿਰਫ਼ ਕਨਵੈਨਸ਼ਨਾਂ ’ਤੇ ਆਧਾਰਿਤ ਜ਼ੀਰੋ-ਮੈਕ੍ਰੋ ਇੰਟਰਫੇਸ ਪਰਿਭਾਸ਼ਾ

[hpc](https://github.com/i18n-site/hpc) ਦੀ ਡਾਇਰੈਕਟਰੀ ਕਨਵੈਨਸ਼ਨ ਦਾ ਹਵਾਲਾ ਲਓ: ਰੂਟ ਡਾਇਰੈਕਟਰੀ ਦੇ ਪਬਲਿਕ ਸਬਮੋਡੀਊਲਾਂ ਨੂੰ ਸਕੈਨ ਕਰਨ ’ਤੇ ਉਹ ਸੰਬੰਧਿਤ ਰੂਟ ਗਰੁੱਪ ਬਣ ਜਾਂਦੇ ਹਨ; ਸਬਮੋਡੀਊਲ ਦੇ ਪਬਲਿਕ ਅਸਿੰਕਰੋਨਸ ਫੰਕਸ਼ਨ ਸਿੱਧੇ ਇੰਟਰਫੇਸ ਵਜੋਂ ਉਪਲਬਧ ਹੁੰਦੇ ਹਨ, ਇਸ ਲਈ ਬਿਜ਼ਨੈੱਸ ਫੰਕਸ਼ਨਾਂ ’ਤੇ ਪ੍ਰੋਸੀਜ਼ਰ ਮੈਕ੍ਰੋ ਲਗਾਉਣ ਦੀ ਲੋੜ ਨਹੀਂ।

ਉਦਾਹਰਨ ਲਈ, ਡਾਇਰੈਕਟਰੀ ਮੈਪਿੰਗ ਇਸ ਤਰ੍ਹਾਂ ਹੈ:

- api/mod.rs ਵਿੱਚਲਾ pub mod pub_api ਰੂਟ ਮੋਡੀਊਲ gen::pub_api ਵਜੋਂ ਉਪਲਬਧ ਹੁੰਦਾ ਹੈ।
- api/auth.rs ਵਿੱਚਲਾ pub async fn signin ਉਸ ਗਰੁੱਪ ਦੇ ਅਧੀਨ ਇੱਕ ਇੰਟਰਫੇਸ ਵਜੋਂ ਉਪਲਬਧ ਹੁੰਦਾ ਹੈ।

ਪੈਰਾਮੀਟਰਾਂ ਨੂੰ ਉਨ੍ਹਾਂ ਦੇ ਟਾਈਪ ਅਨੁਸਾਰ ਸਿੰਟੈਕਸ ਪਾਰਸਿੰਗ ਦੌਰਾਨ ਆਪਣੇ ਆਪ ਵੱਖ ਕੀਤਾ ਜਾਂਦਾ ਹੈ:

- ਫਰੇਮਵਰਕ ਪ੍ਰਿਮਿਟਿਵ ਅਤੇ ਹੈਂਡਲਰ—ਜਿਨ੍ਹਾਂ ਵਿੱਚ &Ctx, SetCookie, SetHeader ਅਤੇ StreamTx ਸ਼ਾਮਲ ਹਨ—ਫਰੰਟਐਂਡ ਪੈਰਾਮੀਟਰ ਸੂਚੀ ਵਿੱਚ ਨਹੀਂ ਜਾਂਦੇ।
- ਐਕਸਟ੍ਰੈਕਟਰਾਂ ਨੂੰ ਇਕਸਾਰ ਢੰਗ ਨਾਲ Ext ਰਾਹੀਂ ਘੋਸ਼ਿਤ ਕੀਤਾ ਜਾਂਦਾ ਹੈ, ਜਿਵੇਂ Ext(user): Ext<AuthUser>। ਬਿਜ਼ਨੈੱਸ ਟਾਈਪਾਂ ਲਈ ਪੂਰਾ ਪਾਥ ਲਿਖੋ, ਜਿਵੇਂ Ext<hio_srv_mw::Ip> ਜਾਂ Ext<hio_api_cookie::DeviceId>; ਸਰਵਰ-ਸਾਈਡ ਕੰਟੈਕਸਟ ਉਨ੍ਹਾਂ ਨੂੰ ਆਪਣੇ ਆਪ ਐਕਸਟ੍ਰੈਕਟ ਕਰਦਾ ਹੈ।
- ਬਾਕੀ ਸਾਰੇ ਪੈਰਾਮੀਟਰ ਘੋਸ਼ਣਾ ਦੇ ਕ੍ਰਮ ਅਨੁਸਾਰ ਫਰੰਟਐਂਡ ਕਾਲ ਦੇ ਇਨਪੁੱਟ ਪੈਰਾਮੀਟਰਾਂ ਵਿੱਚ ਮੈਪ ਹੁੰਦੇ ਹਨ ਅਤੇ ਸਮੁੱਚਾ ਡਾਟਾ icode ਨਾਲ ਟ੍ਰਾਂਸਮਿਟ ਹੁੰਦਾ ਹੈ।

ਬਿਜ਼ਨੈੱਸ ਫੰਕਸ਼ਨ ਲਿਖਣ ਦੀ ਉਦਾਹਰਨ:

```rust
use hio_api_core::{Ext, Result, SetCookie, State, StreamTx};
use icode::{Decode, Encode};

#[derive(Encode, Decode)]
pub struct User {
  pub id: u64,
  pub name: String,
}

#[derive(Encode, Decode)]
pub enum SigninErr {
  BadPassword,
  Locked,
}

// ਇਕ-ਆਰਗੂਮੈਂਟ ਕਾਲ: ਕਸਟਮ ਐਰਰ ਟਾਈਪ ਦੀ ਲੋੜ ਨਾ ਹੋਣ ’ਤੇ ਦੂਜਾ ਜੀਨੈਰਿਕ ਪੈਰਾਮੀਟਰ ਛੱਡ ਦਿਓ
pub async fn info(id: u64) -> Result<User> {
  Ok(User {
    id,
    name: "demo".into(),
  })
}

// ਕਸਟਮ ਐਕਸਟ੍ਰੈਕਟਰ ਅਤੇ ਸਖ਼ਤ-ਟਾਈਪ ਵਾਲਾ ਬਿਜ਼ਨੈੱਸ ਐਰਰ
pub async fn profile(
  user: Ext<AuthUser>,
  ip: Ext<hio_srv_mw::Ip>,
) -> Result<User, SigninErr> {
  let _ = ip;
  Ok(User {
    id: user.id,
    name: user.name,
  })
}

// ਰਿਸਪਾਂਸ ਹੈਡਰ ਲਿਖਣ ਵਾਲਾ ਇੰਟਰਫੇਸ: ਸਿਗਨੇਚਰ ਵਿੱਚ SetCookie ਜਾਂ SetHeader ਹੋਣ ’ਤੇ ਜਨਰੇਟ ਕੀਤੇ ਕੋਡ ਦੇ writes_head ਨੂੰ true ਵਜੋਂ ਚਿੰਨ੍ਹਿਤ ਕਰੋ
pub async fn signin(
  device: Ext<hio_api_cookie::DeviceId>,
  token: Ext<hio_api_captcha::CaptchaToken>,
  cookie: SetCookie,
  mail: String,
  pwd: String,
) -> Result<User, SigninErr> {
  let _ = device;
  if token.as_ref().is_none() {
    // ਕੈਪਚਾ ਸਟੇਟਸ ਕੋਡ ਵਾਪਸ ਕਰੋ ਅਤੇ ਵਿਕਲਪਿਕ challenge ਪੇਲੋਡ ਸ਼ਾਮਲ ਕਰੋ
    return Err(State::Captcha.with(&gen_challenge().await?));
  }
  if pwd.len() < 6 {
    // ਬਿਜ਼ਨੈੱਸ ਐਰਰ ? ਰਾਹੀਂ ਆਪਣੇ ਆਪ ਸਖ਼ਤ-ਟਾਈਪ ਵਾਲੇ ਐਰਰ ਫ੍ਰੇਮ ਵਿੱਚ ਬਦਲ ਜਾਂਦੇ ਹਨ
    Err(SigninErr::BadPassword)?;
  }
  cookie.set_max("sid", "token_val");
  Ok(User { id: 1, name: mail })
}

// ਸਰਵਰ-ਸਾਈਡ ਸਟ੍ਰੀਮਿੰਗ ਪੁਸ਼: StreamTx ਰਾਹੀਂ ਲਗਾਤਾਰ ਆਈਟਮ ਭੇਜੋ
pub async fn complete(
  tx: StreamTx<String>,
  prompt: String,
) -> Result<()> {
  for token in run_infer(&prompt) {
    // ਕਲਾਇੰਟ ਦੇ ਕਨੈਕਸ਼ਨ ਟੁੱਟਣ ’ਤੇ send ਐਰਰ ਵਾਪਸ ਕਰਦਾ ਹੈ; ਉੱਪਰਲੇ ਟਾਸਕ ਨੂੰ ਤੁਰੰਤ ਬੰਦ ਕਰਕੇ ਸਰੋਤ ਛੱਡ ਦਿਓ
    if tx.send(&token).await.is_err() {
      break;
    }
  }
  Ok(())
}
```

### ਐਕਸਟ੍ਰੈਕਟਰ ਅਤੇ ਇੱਕੋ ਬੈਚ ਦਾ ਕੈਸ਼

ਇੱਕੋ ਬੈਚ ਦੀਆਂ ਕੰਕਰੰਟ ਕਾਲਾਂ ਰਿਕਵੈਸਟ ਕੰਟੈਕਸਟ Ctx ਸਾਂਝਾ ਕਰਦੀਆਂ ਹਨ। ਕਸਟਮ ਐਕਸਟ੍ਰੈਕਟਰ ਨੇ Extract ਲਾਗੂ ਕਰਨ ਮਗਰੋਂ, ਉਹ TypeId ਅਨੁਸਾਰ ਥ੍ਰੈੱਡ-ਲੋਕਲ ਕੰਟੈਕਸਟ ਵਿੱਚ ਕੈਸ਼ ਹੋ ਜਾਂਦਾ ਹੈ, ਜਿਸ ਨਾਲ ਕਈ ਕੰਕਰੰਟ ਸਬ-ਕਾਲਾਂ ਨੂੰ ਲੌਗਇਨ ਸਥਿਤੀ ਜਾਂ ਡੇਟਾਬੇਸ ਦੁਬਾਰਾ ਪੁੱਛਣ ਦੀ ਲੋੜ ਨਹੀਂ ਪੈਂਦੀ।

```rust
use hio_api_core::{Ctx, Extract, Result, State};

pub struct AuthUser {
  pub id: u64,
  pub name: String,
}

impl Extract for AuthUser {
  async fn from_ctx(ctx: &Ctx) -> Result<Self> {
    let device = ctx.extract::<hio_api_cookie::DeviceId>().await?;
    let Some(user) = load_session(device.bin()).await? else {
      // ਫਰੇਮਵਰਕ ਸਟੇਟਸ ਕੋਡ ਰਾਹੀਂ ਮੌਜੂਦਾ ਸਬ-ਕਾਲ ਨੂੰ ਸਿੱਧਾ ਰੋਕੋ
      return Err(State::NeedSignin.into());
    };
    Ok(user)
  }
}
```

### ਰਾਈਟ-ਹੈਡਰ ਬੈਰੀਅਰ ਅਤੇ ਕੰਕਰੰਟ ਨਿਰਭਾਗ

HTTP ਰਿਸਪਾਂਸ ਹੈਡਰ ਪਹਿਲੇ ਰਿਸਪਾਂਸ ਬਾਡੀ ਫ੍ਰੇਮ ਤੋਂ ਪਹਿਲਾਂ ਜ਼ਰੂਰ ਭੇਜੇ ਜਾਣੇ ਚਾਹੀਦੇ ਹਨ; ਨਹੀਂ ਤਾਂ ਸਰਵਰ ਬਾਅਦ ਵਿੱਚ Set-Cookie ਨਹੀਂ ਭੇਜ ਸਕਦਾ।

ਕੋਡ ਜਨਰੇਟਰ ਬਿਜ਼ਨੈੱਸ ਫੰਕਸ਼ਨ ਦੇ ਸਿਗਨੇਚਰ ਅਨੁਸਾਰ RpcHandler::writes_head(&self, func_id: u32) -> bool ਬਣਾਉਂਦਾ ਹੈ। ਸਰਵਰ ਬੈਚ ਵਿੱਚ ਰਾਈਟ-ਹੈਡਰ ਕਾਲਾਂ ਦੀ ਮੌਜੂਦਗੀ ਅਨੁਸਾਰ ਆਉਟਪੁੱਟ ਮੋਡ ਬਦਲਦਾ ਹੈ:

- ਜੇ ਸਧਾਰਨ ਬੈਚ ਵਿੱਚ ਕੋਈ ਰਾਈਟ-ਹੈਡਰ ਇੰਟਰਫੇਸ ਨਹੀਂ ਹੁੰਦਾ, ਤਾਂ ਬਾਹਰਲਾ ਮਿਡਲਵੇਅਰ ਹੈਡਰ ਲਿਖਦੇ ਹੀ HTTP ਰਿਸਪਾਂਸ ਹੈਡਰ ਭੇਜ ਦਿੰਦਾ ਹੈ; ਸਬ-ਕਾਲਾਂ ਕੰਕਰੰਟ ਨਿਰਭਾਗ ਹੁੰਦੀਆਂ ਹਨ ਅਤੇ ਪੂਰਾ ਹੋਣ ਦੇ ਕ੍ਰਮ ਅਨੁਸਾਰ ਫ੍ਰੇਮ ਵਾਪਸ ਲਿਖਦੀਆਂ ਹਨ।
- ਜਦੋਂ ਬੈਚ ਵਿੱਚ ਲਿਖ-ਹੈੱਡਰ ਇੰਟਰਫੇਸ਼ ਸ਼ਾਮਲ ਹੋਣ, ਤਾਂ ਸਾਰੇ ਸਬ-ਕਾਲ ਇੱਕੋ ਸਮੇਂ ਕੰਕਰੰਟ ਸ਼ੁਰੂ ਹੁੰਦੇ ਰਹਿੰਦੇ ਹਨ, ਪਰ ਸਾਰੇ ਲਿਖ-ਹੈੱਡਰ ਇੰਟਰਫੇਸ਼ ਪੂਰੇ ਹੋਣ ਤੱਕ HTTP ਰਿਸਪਾਂਸ ਹੈੱਡਰ ਭੇਜਣਾ ਮੁਲਤਵੀ ਰੱਖਿਆ ਜਾਂਦਾ ਹੈ; ਪਹਿਲਾਂ ਪੂਰੇ ਹੋਈਆਂ ਆਮ ਕਾਲ ਫ੍ਰੇਮਾਂ ਆਰਾਮਿਕ ਮੈਮੋਰੀ ਬਫ਼ਰ ਵਿੱਚ ਰੱਖੀਆਂ ਜਾਂਦੀਆਂ ਹਨ, ਆਖ਼ਰੀ ਲਿਖ-ਹੈੱਡਰ ਇੰਟਰਫੇਸ਼ ਪੂਰਾ ਹੋਣ ਜਾਂ ਸਮੇਂ ਤੋਂ ਪਹਿਲਾਂ ਖ਼ਤਮ ਹੋਣ ’ਤੇ ਰਿਸਪਾਂਸ ਹੈੱਡਰਾਂ ਦਾ ਮੇਰਜ ਕਰਕੇ ਤੁਰੰਤ ਹੈੱਡਰ ਭੇਜੇ ਜਾਂਦੇ ਹਨ, ਫਿਰ ਬਫ਼ਰ ਖ਼ਾਲੀ ਕਰਕੇ ਸਿੱਧੀ ਸਟ੍ਰੀਮਿੰਗ ਆਉਟਪੁੱਟ ਮੁੜ ਸ਼ੁਰੂ ਕੀਤੀ ਜਾਂਦੀ ਹੈ।

### ਰੂਟਿੰਗ, ਮਿਡਲਵੇਅਰ ਅਤੇ ਸਟਾਰਟਅੱਪ

ਰੂਟਿੰਗ ਚੇਨ-ਆਧਾਰਿਤ ਜਨਰਿਕ ਅਸੈਂਬਲੀ ਦੀ ਵਰਤੋਂ ਕਰਦੀ ਹੈ ਅਤੇ ਆਮ HTTP ਰੂਟਾਂ ਨੂੰ ਗਰੁੱਪ ਬੈਚ ਪ੍ਰੋਸੈਸਿੰਗ ਰੂਟਾਂ ਨਾਲ ਇਕੱਠੇ ਚਲਾਉਣ ਦਾ ਸਮਰਥਨ ਕਰਦੀ ਹੈ; ਸਾਰੀਆਂ ਰੂਟਾਂ ਅਤੇ ਮਿਡਲਵੇਅਰ ਕੰਪਾਈਲ-ਸਮੇਂ ’ਤੇ ਮੋਨੋਮੌਰਫਿਕ ਕਰਕੇ ਜੋੜੇ ਜਾਂਦੇ ਹਨ, ਇਸ ਲਈ ਡਾਇਨਾਮਿਕ ਡਿਸਪੈਚ ਦਾ ਕੋਈ ਓਵਰਹੈੱਡ ਨਹੀਂ ਹੁੰਦਾ। ਲੇਅਰਾਂ ਨੂੰ ਰਜਿਸਟਰੀ ਕਰਨ ਦੇ ਕ੍ਰਮ ਅਨੁਸਾਰ ਅੰਦਰੋਂ ਬਾਹਰ ਵੱਲ ਲਪੇਟਿਆ ਜਾਂਦਾ ਹੈ; ਬਾਅਦ ਵਿੱਚ ਰਜਿਸਟਰ ਕੀਤੀਆਂ ਲੇਅਰਾਂ ਬਾਹਰੀ ਪੱਥਰ ’ਤੇ ਰਹਿੰਦੀਆਂ ਹਨ ਅਤੇ ਰਿਕਵੈਸਟ ਸਭ ਤੋਂ ਪਹਿਲਾਂ ਉਨ੍ਹਾਂ ਨੂੰ ਪਹੁੰਚਦੀ ਹੈ।

```rust
use hio::srv::Server;
use hio_api_captcha::CAPTCHA_HEADER;
use hio_api_cookie::CookieI;
use hio_srv::{Response, Router};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

#[path = "gen/mod.rs"]
mod r#gen;

pub async fn run() -> hio::IoResult<()> {
  // ਖੁੱਲ੍ਹਾ ਗਰੁੱਪ: ਡਿਵਾਈਸ ਪਹਿਚਾਣ Cookie ਮਿਡਲਵੇਅਰ ਮਾਊਂਟ ਕਰਨਾ
  let pub_route = Router::new()
    .put("/pub", r#gen::pub_api::service())
    .layer(CookieI::new());

  // ਪ੍ਰਮਾਣੀਕਰਨ ਗਰੁੱਪ: ਲੋੜ ਅਨੁਸਾਰ ਸੁਤੰਤਰ ਮਿਡਲਵੇਅਰ ਜੋੜ ਕੇ ਬਾਅਦ ਵਿੱਚ ਮੁੱਖ ਰੂਟ ਵਿੱਚ ਸ਼ਾਮਲ ਕੀਤਾ ਜਾ ਸਕਦਾ ਹੈ
  let auth_route = Router::new()
    .put("/auth", r#gen::auth_api::service())
    .layer(CookieI::new());

  let app = Router::new()
    // ਆਮ HTTP ਰੂਟ
    .get("/health", || async { Response::ok("ok") })
    .merge(pub_route)
    .merge(auth_route)
    // ਸਾਂਝਾ ਬਾਹਰੀ ਮਿਡਲਵੇਅਰ
    .layer(RealIp::new().trusted())
    .layer(
      Cors::new()
        .with_origin(CorsOrigin::Fixed(vec!["https://example.com".to_owned()]))
        // ਡਿਵਾਈਸ Cookie ਦੇ ਕਰਾਸ-ਓਰਿਜਿਨ ਲਈ ਕ੍ਰੈਡੈਂਸ਼ਲ ਸਪਸ਼ਟ ਤੌਰ ’ਤੇ ਚਾਲੂ ਕਰਨੇ ਪੈਂਦੇ ਹਨ
        .with_credential(true)
        // ਕੈਪਚਾ ਮੁੜ-ਪ੍ਰਯਾਸ ਹੈੱਡਰ ਨੂੰ ਸਪਸ਼ਟ ਤੌਰ ’ਤੇ ਆਗਿਆ ਦੇਣੀ ਪੈਂਦੀ ਹੈ
        .allow_header(CAPTCHA_HEADER),
    )
    .layer(BodyLimit::new(1024 * 1024))
    .layer(TraceLog::new());

  Server::bind("0.0.0.0:443")?
    .with_tls(tls_cfg)
    .with_ctrl_c()
    .serve(app)
    .await
}
```

ਨੀਚਲੇ ਪੱਥਰ ’ਤੇ hio_srv::Server ਸਪਸ਼ਟ ਡ੍ਰਾਈਵਰ ਐਂਟਰੀਆਂ Server::on(core, addr) ਅਤੇ Server::with_listener(listener) ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ; h3 ਫੀਚਰ ਚਾਲੂ ਹੋਣ ’ਤੇ, with_alt_svc ਅਤੇ serve_h3(app, h3_cfg) ਰਾਹੀਂ ਇੱਕੋ ਪੋਰਟ ’ਤੇ HTTP/1.1, HTTP/2 ਅਤੇ HTTP/3 ਨੂੰ ਇੱਕੋ ਸਮੇਂ ਸਰਵ ਕੀਤਾ ਜਾ ਸਕਦਾ ਹੈ, ਜੋ ਉਹੀ ਰੂਟਿੰਗ, ਮਿਡਲਵੇਅਰ ਅਤੇ ਸਟਾਪ-ਫਲੈਗ ਸਾਂਝੇ ਕਰਦੇ ਹਨ।

### ਮਿਡਲਵੇਅਰ ਅਤੇ ਰਿਕਵੈਸਟ ਯੂਟਿਲਿਟੀਜ਼

[set_cookie](https://atomgit.com/i18n-site/rs/tree/main/set_cookie) ਅਤੇ [x_real_ip](https://atomgit.com/i18n-site/rs/tree/main/x_real_ip) ਤੋਂ ਥ੍ਰੈੱਡ-ਲੋਕਲ ਮਿਡਲਵੇਅਰ ਅਤੇ ਐਕਸਟ੍ਰੈਕਟਰ ਤਿਆਰ ਕੀਤੇ ਗਏ ਹਨ। ਡਿਵਾਈਸ Cookie `hio_api_cookie` ਵੱਲੋਂ, ਆਮ HTTP ਮਿਡਲਵੇਅਰ `hio_srv_mw` ਵੱਲੋਂ ਅਤੇ ਕੈਪਚਾ ਕ੍ਰੈਡੈਂਸ਼ਲ `hio_api_captcha` ਵੱਲੋਂ ਪ੍ਰਦਾਨ ਕੀਤੇ ਜਾਂਦੇ ਹਨ:

- CookieI: ਕੇਵਲ ਇੱਕ i Cookie ਵਰਤਿਆ ਜਾਂਦਾ ਹੈ, ਜਿਸ ਦਾ ਮੁੱਲ ਛੇ ਬਾਈਟ ਦਾ ਡਿਵਾਈਸ ਪਹਿਚਾਣ ਅਤੇ ਨਿਰਧਾਰਤ-ਲੰਬਾਈ ਵਾਲੇ ਚਾਰ ਅੱਖਰਾਂ ਦਾ ਜਾਰੀ-ਤਾਰੀਖ਼ ਹੁੰਦਾ ਹੈ; ਜੇ ਗਾਇਬ ਜਾਂ ਅਭਾਵਿਕ ਹੋਵੇ, ਤਾਂ ਯਾਦ੍ਰਿਚਛਿਕ ਬਾਈਟ ਬਣਾ ਕੇ base64url ਵਿੱਚ ਐਨਕੋਡ ਕਰਕੇ ਭੇਜੇ ਜਾਂਦੇ ਹਨ, ਗੁਣ HttpOnly, Secure, Path=/, Partitioned ਹਨ, ਅਤੇ ਵੈਧਤਾ ਵੱਧ ਤੋਂ ਵੱਧ ਚਾਰ ਸੌ ਦਿਨ ਰੱਖੀ ਜਾਂਦੀ ਹੈ।
- ਆਟੋ-ਨਵੀਨੀਕਰਨ: ਜੇ ਜਾਰੀ-ਤਾਰੀਖ਼ ਡਿਫਾਲਟ ਲਗਭਗ ਬਾਰਾਂ ਦਿਨਾਂ ਦੇ ਨਵੀਨੀਕਰਨ ਅੰਤਰਾਲ ਤੋਂ ਅੱਗੇ ਹੋਵੇ ਜਾਂ ਭਵਿੱਖ ਵਿੱਚ ਹੋਵੇ, ਤਾਂ ਉਹੀ i ਮੁੜ ਭੇਜ ਕੇ ਜਾਰੀ-ਤਾਰੀਖ਼ ਅੱਪਡੇਟ ਕੀਤੀ ਜਾਂਦੀ ਹੈ; ਅੰਤਰਾਲ ਦੇ ਅੰਦਰ ਆਉਣ ਵਾਲੀਆਂ ਰਿਕਵੈਸਟਾਂ ਰਿਸਪਾਂਸ ਹੈੱਡਰ ਨਹੀਂ ਲਿਖਦੀਆਂ। ਐਜ ਪ੍ਰਾਕਸੀ ਪਹਿਲੇ 22 ਅੱਖਰਾਂ ਨੂੰ ਸਥਿਰ ਰੂਟਿੰਗ ਕੀ ਵਜੋਂ ਲੈਂਦਾ ਹੈ।
- ਡੋਮੇਨ ਨੀਤੀ: ਡਿਫਾਲਟ ਤੌਰ ’ਤੇ CookieDomain::AUTO_TLD ਵਰਤ ਕੇ ਰਿਕਵੈਸਟ Host ਤੋਂ ਅੰਤ ਦਾ ਮੁੱਖ ਡੋਮੇਨ ਲੇਬਲ ਕੱਢਿਆ ਜਾਂਦਾ ਹੈ (ਲੇਬਲਾਂ ਦੀ ਗਿਣਤੀ with_tld_level ਨਾਲ ਸਮਾਯੋਜਿਤ ਕੀਤੀ ਜਾ ਸਕਦੀ ਹੈ); CookieDomain::fixed ਨਾਲ ਨਿਰਧਾਰਤ ਡੋਮੇਨ ਜਾਂ CookieDomain::HOST_ONLY ਨਾਲ ਕੇਵਲ ਮੌਜੂਦਾ Host ਲਈ ਵਰਤੋਂ ਦਾ ਵਿਕਲਪ ਵੀ ਉਪਲਬਧ ਹੈ।
- RealIp: ਡਿਫਾਲਟ ਤੌਰ ’ਤੇ ਪ੍ਰਾਕਸੀ ਰਿਕਵੈਸਟ ਹੈੱਡਰਾਂ ’ਤੇ ਭਰੋਸਾ ਨਹੀਂ ਕੀਤਾ ਜਾਂਦਾ। .trusted() ਕਾਲ ਕਰਨ ਤੋਂ ਬਾਅਦ CF-Connecting-IP, X-Real-IP ਅਤੇ X-Forwarded-For ਦੇ ਪ੍ਰਾਥਮਿਕਤਾ ਕ੍ਰਮ ਅਨੁਸਾਰ ਕਲਾਇੰਟ ਦਾ ਅਸਲ ਪਤਾ ਵਿਸ਼ਲੇਸ਼ਣ ਕੀਤਾ ਜਾਂਦਾ ਹੈ; ਮੈਚ ਨਾ ਹੋਣ ਜਾਂ ਭਰੋਸਾ ਚਾਲੂ ਨਾ ਹੋਣ ’ਤੇ ਕਨੈਕਸ਼ਨ ਦੇ ਪੀਅਰ ਪਤੇ ’ਤੇ ਵਾਪਸ ਆ ਜਾਂਦਾ ਹੈ।
- CaptchaToken: ਮੁੜ-ਪ੍ਰਯਾਸ ਰਿਕਵੈਸਟ ਹੈੱਡਰ c ਵਿੱਚ ਮੌਜੂਦ base64url ਕੈਪਚਾ ਕ੍ਰੈਡੈਂਸ਼ਲ ਪੜ੍ਹ ਕੇ ਕੰਟੈਕਸਟ ਵਿੱਚ ਢਾਲਿਆ ਜਾਂਦਾ ਹੈ, ਤਾਂ ਜੋ ਇੰਟਰਫੇਸ ਇਸ ਦੀ ਜਾਂਚ ਕਰ ਸਕੇ।
- Cors: CorsOrigin::Any, CorsOrigin::Echo ਅਤੇ CorsOrigin::Fixed ਦਾ ਸਮਰਥਨ ਕਰਦਾ ਹੈ ਅਤੇ OPTIONS ਪ੍ਰੀਫਲਾਈਟ ਰਿਕਵੈਸਟਾਂ ਨੂੰ ਆਟੋਮੈਟਿਕ ਤੌਰ ’ਤੇ ਰੋਕ ਕੇ 204 ਵਾਪਸ ਕਰਦਾ ਹੈ; ਡਿਫਾਲਟ ਤੌਰ ’ਤੇ ਕੇਵਲ content-type ਦੀ ਆਗਿਆ ਹੁੰਦੀ ਹੈ, ਅਤੇ ਕੈਪਚਾ ਹੈੱਡਰ allow_header(hio_api_captcha::CAPTCHA_HEADER) ਰਾਹੀਂ ਜੋੜਿਆ ਜਾਂਦਾ ਹੈ।
- BodyLimit: ਮਿਡਲਵੇਅਰ ਪੜਾਅ ’ਤੇ ਰਿਕਵੈਸਟ ਬਾਡੀ ਦੀ ਬਾਈਟ ਲੰਬਾਈ ਉੱਪਰੀ ਸੀਮਾ ਦੀ ਜਾਂਚ ਕਰਦਾ ਹੈ; ਸੀਮਾ ਪਾਰ ਹੋਣ ’ਤੇ 413 Payload Too Large ਵਾਪਸ ਕੀਤਾ ਜਾਂਦਾ ਹੈ।
- TraceLog: ਸੰਬੰਧਿਤ Info ਲੌਗ ਟਾਰਗੇਟ ਸਰਗਰਮ ਹੋਣ ’ਤੇ ਹਰ ਰਿਕਵੈਸਟ ਦਾ ਮੈਥਡ, ਪਾਥ, ਸਟੇਟਸ ਕੋਡ, ਪੀਅਰ ਪਤਾ ਅਤੇ ਮਾਈਕ੍ਰੋਸਕਿੰਡ ਟਿਮਿੰਗ ਰਿਕਾਰਡ ਕਰਦਾ ਹੈ।

## ਲਾਈਨ ਪ੍ਰੋਟੋਕੋਲ ਅਤੇ ਸਟੇਟਸ ਕੋਡ

### ਰਿਕਵੈਸਟ ਅਤੇ ਰਿਸਪਾਂਸ ਫ੍ਰੇਮ-ਵੰਡ

ਰਿਕਵੈਸਟ ਮੈਥਡ ਨਿਰਧਾਰਤ ਤੌਰ ’ਤੇ PUT ਹੈ ਅਤੇ ਰਿਕਵੈਸਟ ਬਾਡੀ ਵਿੱਚ icode ਵਿੱਚ ਐਨਕੋਡ ਕੀਤਾ ਇੱਕੋ CallLi ਹੁੰਦਾ ਹੈ:

- id_li: ਕਾਲ ਕ੍ਰਮ-ਸੰਖਿਆਵਾਂ ਦੀ ਸੂਚੀ; ਇੱਕੋ ਬੈਚ ਵਿੱਚ ਕੋਈ ਵੀ ਕ੍ਰਮ-ਸੰਖਿਆ ਦੁਹਰਾਈ ਨਹੀਂ ਜਾਂਦੀ
- func_li: ਫੰਕਸ਼ਨ ਐਨਿਊਮਰੇਸ਼ਨ ਨੰਬਰਾਂ ਦੀ ਸੂਚੀ
- arg_li: ਸੰਬੰਧਿਤ ਇਨਪੁੱਟ ਪੈਰਾਮੀਟਰਾਂ ਦੀ icode-ਐਨਕੋਡਿਡ ਬਾਈਟ ਸੂਚੀ

ਰਿਸਪਾਂਸ ਵਜੋਂ HTTP 200 ਵਾਪਸ ਕੀਤਾ ਜਾਂਦਾ ਹੈ ਅਤੇ HTTP/1.1 ਦੇ Transfer-Encoding: chunked ਜਾਂ HTTP/2, HTTP/3

```text
[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]
```

ਇੱਕੋ ਬੈਚ ਅੰਦਰ ਵੱਖ-ਵੱਖ call_id ਅਸਲ ਪੂਰਾ ਹੋਣ ਦੇ ਕ੍ਰਮ ਅਨੁਸਾਰ ਵਾਪਸ ਲਿਖੇ ਜਾਂਦੇ ਹਨ; ਸਰਵਰ-ਸਾਈਡ ਸਟ੍ਰੀਮਿੰਗ ਇੰਟਰਫੇਸ ਇੱਕੋ call_id ਲਈ ਲਗਾਤਾਰ ਕਈ StreamItem ਫਰੇਮ ਭੇਜਦਾ ਹੈ ਅਤੇ ਅੰਤ ਵਿੱਚ StreamEnd ਜਾਂ ਐਰਰ ਫਰੇਮ ਭੇਜਦਾ ਹੈ। ਜਦੋਂ call_id 0 ਹੁੰਦਾ ਹੈ, ਤਾਂ ਇਹ ਪੂਰੇ ਬੈਚ ਦੀ ਡੀਕੋਡਿੰਗ ਅਸਫਲ, ਗਿਣਤੀ ਜਾਂ ਆਕਾਰ ਸੀਮਾ ਪਾਰ, ਜਾਂ ਹੋਰ ਬੈਚ-ਪੱਧਰੀ ਫਰੇਮ ਐਰਰ ਨੂੰ ਦਰਸਾਉਂਦਾ ਹੈ।

### ਸਟੇਟਸ ਕੋਡ ਦੀ ਪਰਿਭਾਸ਼ਾ

ਅਧੋਲੇ ਪੱਧਰ ’ਤੇ u8 ਤੋਂ ਇੱਕ ਕਾਲ ਦੀ ਸਥਿਤੀ ਦਰਸਾਈ ਜਾਂਦੀ ਹੈ; ਫਰੇਮ ਹੇਠ ਲਿਖੇ ਅਰਥਾਂ ਨੂੰ ਰੱਖਦਾ ਹੈ:

- Ok: ਇਕਾਈ ਕਾਲ ਸਫਲ; ਪੇਲੋਡ ਵਿੱਚ ਵਾਪਸੀ ਮੁੱਲ ਦੇ icode ਬਾਈਟ ਹੁੰਦੇ ਹਨ
- StreamItem: ਸਟ੍ਰੀਮਿੰਗ ਰਾਹੀਂ ਇੱਕ ਡਾਟਾ ਐਂਟਰੀ ਭੇਜੀ ਜਾਂਦੀ ਹੈ; ਪੇਲੋਡ ਵਿੱਚ ਐਂਟਰੀ-ਪ੍ਰਕਾਰ ਦੇ icode ਬਾਈਟ ਹੁੰਦੇ ਹਨ
- StreamEnd: ਸਟ੍ਰੀਮਿੰਗ ਭੇਜਣਾ ਸਧਾਰਨ ਢੰਗ ਨਾਲ ਸਮਾਪਤ; ਪੇਲੋਡ ਖਾਲੀ ਹੁੰਦਾ ਹੈ
- Err: ਬਿਜ਼ਨਸ ਪੱਧਰ ਤੋਂ ਐਰਰ ਵਾਪਸ ਕੀਤਾ ਗਿਆ; ਪੇਲੋਡ ਵਿੱਚ ਇੰਟਰਫੇਸ ਐਰਰ-ਪ੍ਰਕਾਰ ਦੇ icode ਬਾਈਟ ਹੁੰਦੇ ਹਨ
- Captcha: ਮਨੁੱਖ-ਮਸ਼ੀਨ ਪਰੀਖਣ ਦੀ ਲੋੜ ਹੈ; ਪੇਲੋਡ ਵਿੱਚ ਵਿਕਲਪਿਕ ਕੈਪਚਾ ਚੈਲੈਂਜ ਡਾਟਾ ਹੁੰਦਾ ਹੈ
- NeedSignin: ਲੌਗਇਨ ਨਹੀਂ ਕੀਤਾ ਜਾਂ ਲੌਗਇਨ ਸਥਿਤੀ ਅਮਾਨ ਹੋ ਗਈ ਹੈ
- NoPermission: ਅਧਿਕਾਰ ਅਪਰਿਆਪਤ ਹਨ
- RateLimit: ਰੇਟ ਲਿਮਿਟ ਟ੍ਰਿਗਰ ਹੋ ਗਈ ਹੈ
- MissFunc: ਫੰਕਸ਼ਨ ਨੰਬਰ ਮੌਜੂਦ ਨਹੀਂ ਜਾਂ ਪਹਿਲਾਂ ਹੀ ਹਟਾ ਦਿੱਤਾ ਗਿਆ ਹੈ
- ArgsInvalid: ਰਿਕਵੈਸਟ ਬਾਡੀ, ਇਨਪੁੱਟ ਪੈਰਾਮੀਟਰ ਜਾਂ ਕੈਪਚਾ ਰਿਕਵੈਸਟ ਹੈਡਰ ਦੀ ਡੀਕੋਡਿੰਗ ਅਸਫਲ ਰ
- BatchLimit：ਇੱਕ ਬੈਚ ਵਿੱਚ ਕਾਲਾਂ ਦੀ ਗਿਣਤੀ ਜਾਂ ਪੇਲੋਡ ਦਾ ਆਕਾਰ ਸੀਮਾ ਤੋਂ ਪਾਰ ਹੋ ਗਿਆ ਹੈ
- Internal：ਸਰਵਰ ਪੱਖੋਂ ਅਚਾਨਕ ਅੰਦਰੂਨੀ ਤਰੁੱਟੀ
- MiddlewareErr：ਮਿਡਲਵੇਅਰ ਨੇ ਅਸਵੀਕਾਰ ਕਰ ਦਿੱਤਾ ਜਾਂ ਚਲਾਉਣਾ ਅਸਫਲ ਰਹਿਆ

### ਕੈਪਚਾ ਮੁੜ-ਪ੍ਰਯਾਸ ਤੰਤਰ

ਕਈ ਸਮਕਾਲੀ ਉਪ-ਕਾਲ ਇੱਕੋ ਵੇਲੇ Captcha ਨੂੰ ਟ੍ਰਿਗਰ ਕਰਨ ’ਤੇ, ਫਰੰਟਐਂਡ ਕੈਪਚਾ ਪੌਪ-ਅੱਪ ਨੂੰ ਮਰਜ਼ ਨਹੀਂ ਕਰਦਾ, ਸਗੋਂ ਹਰੇਕ call_id ਲਈ ਵੱਖਰੇ ਤੌਰ ’ਤੇ ਯੂਜ਼ਰ ਦੁਆਰਾ ਰਜਿਸਟਰ ਕੀਤੇ ਅਸਿੰਕਰਨਸ ਕੈਪਚਾ ਫੰਕਸ਼ਨ ਨੂੰ ਟ੍ਰਿਗਰ ਕਰਦਾ ਹੈ। ਕ੍ਰੈਡੈਂਸ਼ੀਅਲ ਪ੍ਰਾਪਤ ਕਰਨ ਬਾਅਦ ਇੱਕ ਵਾਰੀ PUT ਰਿਕਵੈਸਟ ਮੁੜ ਭੇਜਦਾ ਹੈ ਅਤੇ HTTP ਰਿਕਵੈਸਟ ਹੈਡਰ c ਰਾਹੀਂ base64url ਕ੍ਰੈਡੈਂਸ਼ੀਅਲ ਸਿੱਧਾ ਸਰਵਰ ਤੱਕ ਪਹੁੰਚਾਉਂਦਾ ਹੈ।

## ਕੋਡ ਜਨਰੇਸ਼ਨ ਅਤੇ ਵਧਦੀ ਅਗਵਾਈ

### ਸਕੈਨਿੰਗ ਅਤੇ ਕਮਾਂਡ ਪੈਰਾਮੀਟਰ

ਕਮਾਂਡ-ਲਾਈਨ ਟੂਲ clap_args ਤੇ ਭਰਤ ਕਰਕੇ ਪੈਰਾਮੀਟਰਾਂ ਨੂੰ ਪਾਰਸ ਕਰਦਾ ਹੈ ਅਤੇ ਨਿਰਦਿਸ਼ਟ ਸੋਰਸ-ਕੋਡ ਡਾਇਰੈਕਟਰੀ ਹੇਠ ਦੇ ਪੱਬਲਿਕ ਮੋਡੀਊਲ ਅਤੇ ਫੰਕਸ਼ਨਾਂ ਨੂੰ ਸਕੈਨ ਕਰਦਾ ਹੈ:

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

- ਪੋਜ਼ੀਸ਼ਨ ਪੈਰਾਮੀਟਰ: Rust API ਸੋਰਸ-ਕੋਡ ਡਾਇਰੈਕਟਰੀ ਦਾ ਪਾਥ (mod.rs ਜਾਂ lib.rs ਸ਼ਾਮਲ)
- --rs: ਜਨਰੇਟ ਕੀਤੇ Rust enumeration, ਰਾਇਟ ਬਾਈਂਡਿੰਗ ਅਤੇ ਡਿਸਪੈਚਰ ਦਾ ਆਉਟਪੁੱਟ ਡਾਇਰੈਕਟਰੀ
- --js: ਜਨ੍ਹਿਤ ਫਰੰਟ-ਐਂਡ encoder/decoder, interface functions ਤੇ type declarations ਦਾ output directory
- --runtime: ਜਨ੍ਹਿਤ code ਵਿੱਚ frontend runtime ਦੇ import ਲਈ path, default ./_.js
- --icode-pkg: ਜਨ੍ਹਿਤ code ਵਿੱਚ icode base runtime package name, default @i18n.site/icode
- --bigint-type: ਨਿਰਦਿਸ਼ਟ type alias ਨੂੰ BigInt encoding/decoding (u64n ਜਾਂ i64n) ਵਜੋਂ map ਕਰਨਾ, comma-separated ਜਾਂ duplicate pass-in support

### Incremental stable enum ਤੇ input parameter struct generation

ਹਰ scan ਤੇ ਪਹਿਲਾਂ ਮੌਜੂਦਾ generated files ਪੜ੍ਹੀਆਂ ਜਾਂਦੀਆਂ ਹਨ, function ਦੇ full name ਅਨੁਸਾਰ original numbering ਨਾਲ align ਕੀਤਾ ਜਾਂਦਾ ਹੈ; ਨਵੇਂ functions ਨੂੰ sequential numbering assign ਕੀਤਾ ਜਾਂਦਾ ਹੈ, deleted functions ਦੇ numbers comment ਵਜੋਂ placeholder ਰਹਿੰਦੇ ਹਨ ਤੇ ਕਦੇ ਵੀ reuse ਨਹੀਂ ਹੁੰਦੇ, ਜੇ ਬਾਅਦ ਵਿੱਚ same-name function restore ਹੋਵੇ ਤਾਂ original number ਹੀ ਵਰਤਿਆ ਜਾਂਦਾ ਹੈ, gray release ਤੇ hot restart ਦੌਰਾਨ version-to-version protocol compatibility ਨਿਊਰਤ ਕਰਨ ਲਈ:

```rust
// DON'T EDIT , GEN BY hio_api_gen

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Func {
  PubInfo = 1,
  // PubLegacy = 2,
  AuthSignin = 3,
  AuthComplete = 4,
}
```

business functions ਦੇ framework parameters ਤੋਂ ਇਲਾਵਾ input parameters ਲਈ, ਹੇਠਾਂ ਦੇ rules ਅਨੁਸਾਰ auto processing:

- zero business parameters ਹੋਣ 'ਤੇ directly empty payload send ਕੀਤਾ ਜਾਂਦਾ ਹੈ, additional struct generate ਨਹੀਂ ਹੁੰਦਾ।
- single business parameter ਖੁਦ custom struct ਹੋਵੇ ਤਾਂ ਉਸੇ struct ਨੂੰ directly reuse ਕੀਤਾ ਜਾਂਦਾ ਹੈ।
- single scalar, container ਜਾਂ enum input, ਤੇ multi-parameter functions, ਸਾਰੇ auto ਤੌਰ 'ਤੇ generated file ਵਿੱਚ hidden input struct synthesize ਕਰਦੇ ਹਨ, ਤਾਂ ਜੋ icode metadata tail-annotation carry ਕੀਤੀ ਜਾ ਸਕੇ, ਜਿਵਾਂ ਨਾਲ future ਵਿੱਚ tail ਵਿੱਚ optional parameters append ਕਰਨ 'ਤੇ old clients ਦੀ compatibility ਨਾ ਟੁੱਟੇ।
- business functions ਜੋ &str ਜਾਂ &[u8] ਨਾਲ parameters receive ਕਰਦੀਆਂ ਹਨ, ਉਹਨਾਂ ਦੇ generated input structs auto ਤੌਰ 'ਤੇ lifetime parameter carry ਕਰਦੇ ਹਨ ਤੇ request buffer ਤੋਂ zero-copy borrowed decoding ਕਰਦੇ ਹਨ; tail ਵਿੱਚ consecutive Option parameters auto icode default-value marker ਨਾਲ append ਹੁੰਦੇ ਹਨ।

### Type reachability tracking ਤੇ validation

scanner ਹਰ route 'ਤੇ exposed interface root type ਤੋਂ start ਕਰਕੇ, input params, return values, StreamTx entries ਤੇ business errors ਦੇ ਰਾਹੀਂ cross-module ਤੇ workspace-referenced custom structs, enums ਤੇ type aliases track ਕਰਦਾ ਹੈ:

- ਸਿਰਫ਼ interface ਤੋਂ actually reachable types ਹੀ generate ਹੁੰਦੇ ਹਨ, internal private data structures frontend ਨਹੀਂ expose ਹੁੰਦੇ।
- generic structs interface ਦੇ concrete params ਅਨੁਸਾਰ monomorphized expand ਹੁੰਦੇ ਹਨ; type aliases auto penetrate-map ਹੁੰਦੇ ਹਨ।
- sync fields 'ਤੇ skip ਤੇ constant default attributes ਦਾ propagation; ਜੇ default value ਵਿੱਚ complex expression ਹੋਵੇ ਜੋ static-end 'ਤੇ evaluate ਨਾ ਹੋ ਸਕੇ ਤਾਂ scan-time error report ਕੀਤੀ ਜਾਂਦੀ ਹੈ।
- full 64-bit precision ਵਾਲੇ integer types ਲਈ, --bigint-type ਰਾਹੀਂ specified alias ਨੂੰ BigInt encoding/decoding ਵਜੋਂ map ਕਰਨਾ support ਹੈ, ਤਾਂ ਜੋ browser ਦੇ double-precision float precision loss ਤੋਂ ਬਚਾਅ ਹੋਵੇ।
- ਜੇ reachable custom type 'ਤੇ icode ਦੇ Encode ਜਾਂ Decode derive missing ਹੋਵੇ, scan-stage ਵਿੱਚ directly file path locate ਕਰਕੇ error report ਕੀਤਾ ਜਾਂਦਾ ਹੈ।

### JS output structure ਤੇ comment pass-through

[icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js) ਦੇ static-compile style 'ਤੇ ਅਧਾਰਿਤ, pure Rust ਨਾਲ frontend code generation, host Node ਜਾਂ Bun runtime dependency ਬਿਨਾਂ:

- structs ਤੇ tuples compact positional array representation 'ਤੇ remain ਕਰਦੇ ਹਨ, compile-time ਵਿੱਚ repeated native combinators ਨੂੰ shared _e.js ਤੇ _d.js ਵਿੱਚ extract ਕੀਤਾ ਜਾਂਦਾ ਹੈ, same-line signature types auto re-export-reuse ਹੁੰਦੇ ਹਨ, bundler 'ਤੇ on-demand tree-shaking ਦੇ ਨਾਲ।
- structs ਲਈ field index constant objects sync-generate ਹੁੰਦੇ ਹਨ, array destructuring ਦੇ ਨਾਲ-ਨਾਲ index constants ਰਾਹੀਂ name-by-name field access ਵੀ support ਕਰਦੇ ਹਨ, zero object-wrapper overhead ਦੇ ਨਾਲ।
- payload-free enums ਨੂੰ named integer constant objects generate ਕੀਤੇ ਜਾਂਦੇ ਹਨ, payload-carrying enums ਨੂੰ discriminable tuple unions generate ਕੀਤੀਆਂ ਜਾਂਦੀਆਂ ਹਨ, business error enums ਤੇ structs auto corresponding call ਦੇ error decoder ਨਾਲ bind ਹੁੰਦੇ ਹਨ।
- ਹਰ interface file ./_.js ਤੋਂ basic call primitives import ਕਰਦਾ ਹੈ, auto function number, input encoder, output decoder ਤੇ error decoder bind ਕਰਦਾ ਹੈ।
- complete .d.ts declaration files ਵੀ sync-produce ਹੁੰਦੇ ਹਨ, TypeScript ਦੇ named tuples ਰਾਹੀਂ ਸਾਰੇ field names, field index constant types ਤੇ enum variant definitions preserve ਕੀਤੇ ਜਾਂਦੇ ਹਨ।
- Rust source-code ਵਿੱਚ ਦੇ doc comments extract ਕੀਤੇ ਜਾਂਦੇ ਹਨ, auto generated .js ਤੇ .d.ts ਵਿੱਚ functions, parameters, structs, fields ਤੇ enum variants 'ਤੇ pass-through ਕੀਤੇ ਜਾਂਦੇ ਹਨ।

## ਫਰੰਟ-ਐਂਡ ਰਾਜਥਾਇਕਸ

### ਰਨ-ਟਾਈਮ ਸੰਰਚਨਾ

Frontend runtime ./_.js State, StatusError ਤੇ ਹੇਠਾਂ ਦੇ environment configuration hooks export ਕਰਦਾ ਹੈ:

```js
import { onStatus, setBase, setBatchCfg, setCaptcha, State } from './_.js'

// API base URL ਜਾਂ route prefix set ਕਰੋ
setBase('/api')

// Optional: batch limit adjust ਕਰੋ (default single-batch max 64 items, 256 KiB)
setBatchCfg({ maxLen: 64, maxBytes: 256 * 1024 })

// Async captcha popup logic register ਕਰੋ, ਹਰ trigger separate call, mutually non-merging
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// Global status-code hook register ਕਰੋ, return value subscription cancellation ਲਈ ਵਰਤੀ ਜਾ ਸਕਦੀ ਹੈ
const off = onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

### Business calls ਤੇ auto batching

Generated frontend functions ordinary async functions ਦੇ equivalent ਹਨ, runtime route-ਅਨੁਸਾਰ pending queue maintain ਕਰਦਾ ਹੈ, ਤੇ last optional parameter ਰਾਹੀਂ signal ਤੇ headers pass-in support:

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// Same event-loop ਵਿੱਚ same route ਵੱਲ calls microtask ਰਾਹੀਂ auto single PUT ਵਿੱਚ merge ਹੁੰਦੀਆਂ
const [user, userProfile] = await Promise.all([
  info(1),
  profile(),
])
// Fields ਨੂੰ destructuring ਜਾਂ struct index constants ਰਾਹੀਂ access ਕੀਤਾ ਜਾ ਸਕਦਾ ਹੈ, additional wrapper object ਬਿਨਾਂ
const [uid, name] = user
console.log(uid, name, user[User.name])

// Strongly-typed business errors auto decode ਕਰਕੇ throw ਕੀਤੀਆਂ ਜਾਂਦੀਆਂ ਹਨ
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('ਪਾਸਵਰਡ ਗਲਤ')
  }
}

// Server-side streaming push AsyncIterable return ਕਰਦਾ ਹੈ, AbortSignal ਰਾਹੀਂ active interruption support
const ac = new AbortController()
for await (const chunk of complete('ਹੈਲੋ', { signal: ac.signal })) {
  processChunk(chunk)
}
```

Batching ਤੇ direct-send rules:

- Same route ਦੇ unary calls queue ਵਿੱਚ enqueue ਹੁੰਦੀਆਂ ਹਨ ਤੇ first entry add ਹੋਣ 'ਤੇ microtask schedule ਕੀਤਾ ਜਾਂਦਾ ਹੈ unified flush ਲਈ; queue items ਜਾਂ encoded bytes limit reach ਹੋਣ 'ਤੇ immediately early-send।
- Captcha request header c ਵਾਲੀ retry calls, single-batch byte threshold ਤੋਂ excess payloads ਤੇ server-side streaming calls auto batching queue bypass ਕਰਕੇ independent PUT requests initiate ਕਰਦੀਆਂ ਹਨ, ਤਾਂ ਜੋ frontend streaming request cancel ਕਰਦੇ ਵੇਲੇ same-batch short calls ਗਲਤੀ ਨਾਲ disconnect ਨਾ ਹੋਣ।

## ਗਤੀਸ਼ੀਲ ਸਰਟੀਫਿਕੇਟ ਕੈਸ਼

Multi-domain TLS ਤੇ QUIC scenarios ਲਈ, certificate loading contract ਤੇ single-core lock-free cache provide ਕੀਤਾ ਜਾਂਦਾ ਹੈ:

- Decoupled storage adapter: hio_cert_trait::CertLoader Send constraint require ਨਹੀਂ ਕਰਦਾ, underlying layer direct thread-local connection pool hold ਕਰ ਸਕਦੀ ਹੈ; load optional SNI accept ਕਰਦਾ ਹੈ (SNI-ਬਿਨਾਂ CertScope::Default return ਕਰ ਸਕਦਾ ਹੈ), ਤੇ Exact ਤੇ Wildcard scope support ਕਰਦਾ ਹੈ।
- Concurrency merging ਤੇ eviction: hio_cert::CertStore single-core Rc shared, concurrent same-domain cold-loads single origin-fetch ਵਿੱਚ merge ਹੋ ਕੇ timeout-controlled; S3-FIFO ਤੇ LRU eviction strategies, empty-result ਤੇ error negative caching ਤੇ background periodic cleanup support।
- Expiry-safe deletion: certificate expiry detect ਹੋਣ 'ਤੇ CertLoader::remove 'ਤੇ leaf certificate SHA-256 fingerprint ਸਮੇਤ ExpiredCert pass ਕੀਤਾ ਜਾਂਦਾ ਹੈ, concurrent renewal scenarios ਵਿੱਚ new certificate ਦੀ accidental deletion ਤੋਂ ਬਚਾਅ ਲਈ।
- Cross-protocol reuse: same CertStore resolve_tcp ਤੇ resolve_quic ਰਾਹੀਂ configured ALPN list ਅਨੁਸਾਰ TCP ਤੇ QUIC server configs generate ਤੇ cache ਕਰਦਾ ਹੈ, ਤੇ SniResolve interface implement ਕਰਕੇ direct TLS handshake 'ਤੇ connect।

## Graceful shutdown ਤੇ zero-interrupt restart

### Shutdown signals ਤੇ connection draining

ਸਰਵਰ hio_signal::ShutdownFlag (Server::with_shutdown_flag ਜਾਂ ਫ਼ਸਾਦਾ Server::with_ctrl_c) ਰਾਹੀਂ ਰੁਕਾਵਟ ਅਤੇ ਸਮਾਪਤੀ ਸੰਕੇਤਾਂ ਨੂੰ ਸੁਣਦਾ ਹੈ:

- ਸੰਕੇਤ ਮਿਲਦੇ ਹੀ ਨਵੇਂ ਕਨੈਕਸ਼ਨਾਂ ਦੀ ਪਹੁੰਚ ਤੁਰੰਤ ਬੰਦ ਕੀਤੀ ਜਾਂਦੀ ਹੈ, ਨਿਸ਼ਕ੍ਰਿਆ ਲੰਬੇ ਕਨੈਕਸ਼ਨਾਂ ਨੂੰ ਜਗਾ ਕੇ ਬੰਦ ਕੀਤਾ ਜਾਂਦਾ ਹੈ; ਨਾਲ ਹੀ ਸਰਗਰਮ HTTP/2 ਅਤੇ HTTP/3 ਕਨੈਕਸ਼ਨਾਂ ਨੂੰ GOAWAY ਫ਼ਰੇਮ ਭੇਜ ਕੇ ਕਲਾਇੰਟ ਨੂੰ ਸਥਾਨਾਂਤਰਣ ਦੀ ਸੂਚਨਾ ਦਿੱਤੀ ਜਾਂਦੀ ਹੈ।
- ਲੰਬਿਤ ਅਨੁਰੋਧਾਂ ਅਤੇ ਸਰਗਰਮ ਸਟ੍ਰੀਮਾਂ ਨੂੰ drain_timeout ਖਿੜਕੀ ਦੇ ਅੰਦਰ ਸੁਭਾਵਿਕ ਤੌਰ 'ਤੇ ਪੂਰਾ ਹੋਣ ਦੀ ਉਡੀਕ ਕੀਤੀ ਜਾਂਦੀ ਹੈ; ਸਮਾਂ ਪੂਰਾ ਹੋਣ ਤੋਂ ਬਾਅਦ ਬਾਕੀ ਕਨੈਕਸ਼ਨਾਂ ਨੂੰ ਕ੍ਰਮਬੱਧ ਢੰਗ ਨਾਲ ਵਾਪਸ ਲੈ ਕੇ ਪ੍ਰਕਿਰਿਆ ਸਮਾਪਤ ਕੀਤੀ ਜਾਂਦੀ ਹੈ।

### Linux ਹੌਟ-ਰੀਸਟਾਰਟ ਅਤੇ systemd ਦਾ ਸਮਨਵਯ

Linux ਦੇ ਹਰ ਕੋਰ ਲਈ ਸੁਤੰਤਰ ਇਵੈਂਟ-ਲੂਪ ਆਰਕੀਟੈਕਚਰ ਨੂੰ ਧਿਆਨ ਵਿੱਚ ਰੱਖਦਿਆਂ, hio_restart ਅਤੇ hio_quic_dcid ਦੇ ਸਮਨਵਯ ਨਾਲ ਸਿਫ਼ਰ-ਪੈਕੇਟ-ਨੁਕਸਾਨ ਵਾਲਾ ਹੌਟ-ਰੀਸਟਾਰਟ ਕਾਰਜਾਨਵਿਤ ਕੀਤਾ ਜਾਂਦਾ ਹੈ:

- ਕਰਨਲ ਸਟ੍ਰੀਮ ਵੰਡ ਅਤੇ TCP ਸਥਾਨਾਂਤਰਣ: ਹਰੇਕ ਵਰਕ ਕੋਰ SO_REUSEPORT ਰਾਹੀਂ ਪੋਰਟ ਨੂੰ ਸੁਣਦਾ ਹੈ; Linux ਅਧੀਨ KernelRouter ਇੱਕ ਸਾਂਝੀ ਮੈਪਿੰਗ ਤਾਲਿਕਾ ਬਣਾਉਂਦਾ ਹੈ ਅਤੇ BpfProg (BPF_PROG_TYPE_SK_REUSEPORT) ਨੂੰ ਮਾਊਂਟ ਕਰਦਾ ਹੈ; ਨਵੀਂ ਇੰਸਟੈਂਸ ਤਿਆਰ ਹੋਣ ਤੋਂ ਬਾਅਦ active_gen ਪੀੜ੍ਹੀ ਨੂੰ ਬਦਲ ਕੇ ਨਵੇਂ ਕਨੈਕਸ਼ਨ ਨੂੰ ਨਵੀਂ ਪ੍ਰਕਿਰਿਆ ਵਿੱਚ ਪਾਇਆ ਜਾਂਦਾ ਹੈ, ਅਤੇ net.ipv4.tcp_migrate_req ਦੇ ਸਹਾਰੇ ਅਜੇ accept ਨਾ ਕੀਤੇ ਗਏ ਹੈਂਡਸ਼ੇਕ ਕਨੈਕਸ਼ਨਾਂ ਨੂੰ ਵੀ ਸਥਾਨਾਂਤਰਿਤ ਕੀਤਾ ਜਾਂਦਾ ਹੈ।
- DCID 'ਤੇ ਆਧਾਰਿਤ QUIC ਰੂਟਿੰਗ: QUIC ਸਰਵਰ ਮੈਜਿਕ-ਨੰਬਰ ਵਰਜ਼ਨ, ਪੀੜ੍ਹੀ ਨੰਬਰ ਅਤੇ ਵਰਕ ਕੋਰ ਨੰਬਰ ਨੂੰ ਲਕਸ਼ਿਤ ਕਨੈਕਸ਼ਨ ਪਛਾਣਕਰਤਾ DcidRoute ਵਿੱਚ ਐਨਕੋਡ ਕਰਦਾ ਹੈ; ਅੱਪਗ੍ਰੇਡ ਖਿੜਕੀ ਦੌਰਾਨ, eBPF ਪ੍ਰੋਗਰਾਮ ਲੰਬੇ-ਸਿਰ ਵਾਲੇ ਹੈਂਡਸ਼ੇਕ ਪੈਕਟਾਂ ਨੂੰ ਨਵੀਂ ਪੀੜ੍ਹੀ ਕੋਲ ਪਹੁੰਚਾਉਂਦਾ ਹੈ ਅਤੇ ਪੁਰਾਣੀ ਪੀੜ੍ਹੀ ਵਾਲੇ ਛੋਟੇ-ਸਿਰ ਵਾਲੇ ਡੇਟਾ ਪੈਕਟਾਂ ਨੂੰ ਪੁਰਾਣੀ ਪ੍ਰਕਿਰਿਆ ਦੇ ਸੰਬੰਧਿਤ ਕੋਰ ਵਿੱਚ ਵਾਪਸ ਭੇਜਦਾ ਹੈ; ਪੁਰਾਣੀ ਪ੍ਰਕਿਰਿਆ HTTP/3 GOAWAY ਜਾਰੀ ਕਰਕੇ ਕਲਾਇੰਟ ਦੇ ਸਥਾਨਾਂਤਰਣ ਦੀ ਮਾਰਗਦਰਸ਼ਨਾ ਕਰਦੀ ਹੈ।
- systemd ਸਮਨਵਯ ਪ੍ਰਕਿਰਿਆ: ਸਰਵਿਸ ਯੂਨਿਟ Type=notify ਮੋਡ ਅਪਣਾਉਂਦੀ ਹੈ; SdNotify ਰਾਹੀਂ systemd ਨੂੰ Ready, Reloading ਅਤੇ Stopping ਸਥਿਤੀਆਂ ਦੀ ਸੂਚਨਾ ਦਿੱਤੀ ਜਾਂਦੀ ਹੈ, ਅਤੇ Unix ਡੋਮੇਨ ਸਾਕੇਟ ਰਾਹੀਂ BPF ਮੈਪਿੰਗ ਤਾਲਿਕਾ ਦੇ ਫ਼ਾਈਲ ਡਿਸਕ੍ਰਿਪਟਰ ਸੌਂਪਣ ਤੋਂ ਬਾਅਦ ਪੁਰਾਣੀ ਇੰਸਟੈਂਸ ਨੂੰ ਖਾਲੀ ਕਰਨ ਦੀ ਸੂਚਨਾ ਦਿੱਤੀ ਜਾਂਦੀ ਹੈ।
- ਡਿਵੈਲਪਮੈਂਟ ਮਸ਼ੀਨਾਂ ਅਤੇ ਪਾਬੰਦ ਵਾਤਾਵਰਣਾਂ ਲਈ ਵਾਪਸੀ ਵਿਕਲਪ: macOS 'ਤੇ ਜਾਂ CAP_BPF / CAP_NET_ADMIN ਅਧਿਕਾਰਾਂ ਦੀ ਘਾਟ ਵਾਲੇ ਵਾਤਾਵਰਣ ਵਿੱਚ, Unix ਡੋਮੇਨ ਸਾਕੇਟ ਰਾਹੀਂ SCM_RIGHTS (handoff_listener) ਰਾਹੀਂ ਸੁਣਨ ਵਾਲੇ ਫ਼ਾਈਲ ਡਿਸਕ੍ਰਿਪਟਰ ਸੌਂਪਣ ਅਤੇ GOAWAY ਨਾਲ ਕਨੈਕਸ਼ਨਾਂ ਨੂੰ ਖਾਲੀ ਕਰਨ ਦੇ ਢੰਗ ਵੱਲ ਸਵੈਚਾਲਿਤ ਤੌਰ 'ਤੇ ਡਾਊਨਗ੍ਰੇਡ ਕੀਤਾ ਜਾਂਦਾ ਹੈ।
