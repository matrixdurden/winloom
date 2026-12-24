// ad: Water
// ad.tr: Su
// param calm "Calm" "Durgunluk": 0.3 [0, 1]
// param tint "Colour" "Renk": #7fb6c9

//--- buf A
// iChannel0: buf A nearest
// Dalga: x şimdiki, y önceki yükseklik. Fare ve damlalar suyu oynatır.
void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    ivec2 p = ivec2(fragCoord), top = ivec2(iResolution.xy) - 1;
    vec2 c = texelFetch(iChannel0, p, 0).xy;
    float around = texelFetch(iChannel0, min(p + ivec2(1, 0), top), 0).x + texelFetch(iChannel0, max(p - ivec2(1, 0), ivec2(0)), 0).x
                 + texelFetch(iChannel0, min(p + ivec2(0, 1), top), 0).x + texelFetch(iChannel0, max(p - ivec2(0, 1), ivec2(0)), 0).x;
    float now = (around * 0.5 - c.y) * mix(0.995, 0.96, calm);
    if (iMouse.x > 0.0) now += 0.35 * exp(-pow(length(fragCoord - iMouse.xy) / 7.0, 2.0)) * sin(iTime * 9.0);
    float k = floor(iTime * 1.6);
    vec2 drop = fract(sin(k * vec2(12.99, 78.23)) * 43758.5) * iResolution.xy;
    if (fract(iTime * 1.6) < 0.1) now -= 0.5 * exp(-pow(length(fragCoord - drop) / 6.0, 2.0));
    fragColor = iFrame < 2 ? vec4(0.0) : vec4(now, c.x, 0.0, 1.0);
}

//--- image
// iChannel0: buf A
// iChannel1: texture pebbles
// Dip için kendi resmini iChannel1 kutusuna koyabilirsin.
void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 e = vec2(1.0, 0.0), r = iResolution.xy;
    vec2 g = vec2(texture(iChannel0, (fragCoord + e) / r).x - texture(iChannel0, (fragCoord - e) / r).x,
                  texture(iChannel0, (fragCoord + e.yx) / r).x - texture(iChannel0, (fragCoord - e.yx) / r).x);
    vec3 n = normalize(vec3(-g * 3.0, 1.0));
    vec2 s = iChannelResolution[1].xy, k = r / s;
    vec2 uv = (fragCoord - 0.5 * r) / (s * max(k.x, k.y)) + 0.5;
    vec3 col = texture(iChannel1, uv + n.xy * 0.05).rgb * mix(vec3(1.0), tint, 0.7);
    col += 0.5 * pow(max(dot(n, normalize(vec3(-0.4, 0.6, 1.4))), 0.0), 60.0) - 0.42;
    fragColor = vec4((col + 0.33) * 1.5, 1.0);
}
