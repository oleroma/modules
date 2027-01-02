package oleroma.engine;

import java.nio.charset.StandardCharsets;
import java.security.GeneralSecurityException;
import java.security.KeyFactory;
import java.security.Signature;
import java.security.spec.X509EncodedKeySpec;
import java.util.Arrays;
import java.util.Base64;
import java.util.HashMap;
import java.util.Map;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** What a published engine says it is (engine/PHONE-UPDATES.md). */
final class EngineManifest {
    /** Its file's name, where it is published and where it is kept. */
    static final String FILE = "engine.txt";

    /** The layout this reads, and the processor the app's library is for. */
    private static final String FORMAT = "1", ABI = "arm64-v8a";

    /** One field of the line: its name, then a text or a plain value. */
    private static final Pattern FIELD = Pattern.compile("\\s*\"(\\w+)\"\\s*:\\s*(?:\"([^\"\\\\]*)\"|([\\w.+-]+))\\s*");
    /** A file's name with nothing in it that leads to another address or folder. */
    private static final Pattern PLAIN = Pattern.compile("[A-Za-z0-9_-][A-Za-z0-9._-]*");
    private static final int SHORT_COMMIT = 7;

    /** How it is named to the user: its version, and a test's branch. */
    final String label;
    /** Goes up with every published build, whatever it was built from. */
    final long build;
    /** Its library: the name on the release, the bytes and their hash. */
    final String file;
    final long size;
    final String sha256;

    private EngineManifest(Map<String, String> m) {
        String version = m.get("version"), commit = m.get("commit");
        String kind = m.get("kind");
        boolean test = kind.equals("test");
        if (!test && !kind.equals("release")) throw new IllegalArgumentException();
        label = test ? version + " test (" + m.get("ref") + ", " + commit.substring(0, Math.min(SHORT_COMMIT, commit.length())) + ")" : version;
        build = Long.parseLong(m.get("build"));
        size = Long.parseLong(m.get("size"));
        file = m.get("file");
        sha256 = m.get("sha256");
        if (version.isEmpty() || build < 0 || size < 0 || sha256.isEmpty() || !PLAIN.matcher(file).matches()) throw new IllegalArgumentException();
    }

    /** The one in {@code text}, once {@code key} has signed it (nothing in it is read before) and {@code app} can run its engine. */
    static EngineManifest read(byte[] text, String key, String app) throws EngineUpdate.Refused {
        int end = 0;
        while (end < text.length && text[end] != '\n') end++;
        byte[] line = Arrays.copyOf(text, end);
        String signature = new String(text, end, text.length - end, StandardCharsets.UTF_8).trim();
        if (!signed(line, signature, key)) throw new EngineUpdate.Refused("Its signature isn't right, so it was left alone.");
        try {
            Map<String, String> m = fields(new String(line, StandardCharsets.UTF_8));
            if (!FORMAT.equals(m.get("format"))) throw new EngineUpdate.Refused("It needs a newer " + app + ".");
            EngineManifest read = new EngineManifest(m);
            if (!ABI.equals(m.get("abi"))) throw new EngineUpdate.Refused("It is for another processor.");
            int api = Integer.parseInt(m.get("api"));
            if (api > Engine.API) throw new EngineUpdate.Refused("Engine " + read.label + " needs a newer " + app + ".");
            if (api < Engine.API) throw new EngineUpdate.Refused("Engine " + read.label + " is too old for this " + app + ".");
            return read;
        } catch (RuntimeException e) {
            throw new EngineUpdate.Refused("Its description can't be read.");
        }
    }

    private static boolean signed(byte[] line, String signature, String key) {
        try {
            byte[] der = Base64.getDecoder().decode(key.replaceAll("-----[^-]*-----|\\s", ""));
            Signature s = Signature.getInstance("SHA256withECDSA");
            s.initVerify(KeyFactory.getInstance("EC").generatePublic(new X509EncodedKeySpec(der)));
            s.update(line);
            return s.verify(Base64.getDecoder().decode(signature));
        } catch (GeneralSecurityException | IllegalArgumentException e) {
            return false;
        }
    }

    /** The line's fields: one flat JSON object, as engine/phone.sh writes it. */
    private static Map<String, String> fields(String line) {
        String t = line.trim();
        if (!t.startsWith("{") || !t.endsWith("}")) throw new IllegalArgumentException();
        t = t.substring(1, t.length() - 1);
        Map<String, String> all = new HashMap<>();
        Matcher field = FIELD.matcher(t);
        for (int at = 0; at < t.length(); at = field.end() + 1) {
            if (!field.find(at) || field.start() != at) throw new IllegalArgumentException();
            if (field.end() < t.length() && t.charAt(field.end()) != ',') throw new IllegalArgumentException();
            all.put(field.group(1), field.group(2) != null ? field.group(2) : field.group(3));
        }
        return all;
    }
}
