package oleroma.engine;

import java.io.ByteArrayInputStream;
import java.io.File;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.KeyPair;
import java.security.KeyPairGenerator;
import java.security.Signature;
import java.util.ArrayList;
import java.util.Base64;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/**
 * "Update engine" without a phone: what is taken, refused, counted and gone back from, over a made-up
 * release signed with a key of its own.
 *   java -cp <classes> oleroma.engine.EngineUpdateReference <engine/android/phone-engine.pub>
 */
final class EngineUpdateReference {
    private static final String AT = "https://engines/";
    private static final byte[] LIBRARY = "an engine".getBytes(StandardCharsets.UTF_8);

    private static KeyPair keys;
    private static String key;
    private static final Map<String, byte[]> release = new HashMap<>();

    public static void main(String[] args) throws Exception {
        String published = Files.readString(Path.of(args[0])).replaceAll("-----[^-]*-----|\\s", "");
        check(published.equals(EngineUpdate.KEY), "the key is the one engines are signed with");
        keys = KeyPairGenerator.getInstance("EC").generateKeyPair();
        key = Base64.getEncoder().encodeToString(keys.getPublic().getEncoded());

        taken();
        refused();
        counted();
        modes();
        System.out.println("engine update: taken, refused, counted and gone back from");
    }

    private static void taken() throws Exception {
        EngineStore s = store();
        check(s.installed() == null && !s.start(0, 0), "none yet");
        publish(7, LIBRARY, "");
        List<String> said = new ArrayList<>();
        check(s.update(AT, EngineUpdateReference::get, 1000, said::add), "a new one");
        check(said.equals(List.of("9.0.0")), "named before its library: " + said);
        check(s.installed().off == null && s.installed().build == 7, "installed");
        check(!s.update(AT, EngineUpdateReference::get, 1000, said::add) && said.size() == 1, "the one there isn't downloaded again");
        check(s.start(500, 0) && Files.mismatch(s.library().toPath(), file(LIBRARY)) < 0, "runs");
        publish(8, LIBRARY, ",\"kind\":\"test\",\"ref\":\"a/b\",\"commit\":\"0123456789\"");
        s.update(AT, EngineUpdateReference::get, 2000, said::add);
        check(s.installed().label.equals("9.0.0 test (a/b, 0123456)"), s.installed().label);
        publish(7, LIBRARY, "");
        refuses(s, "older than the last");
        check(s.installed().build == 8, "the one there stays");
        check(!s.start(2000, 0) && s.installed() == null && !s.library().exists(), "a newer app drops it");
        refuses(s, "older than the last");
    }

    private static void refused() throws Exception {
        EngineStore s = store();
        publish(7, LIBRARY, ",\"api\":" + (Engine.API + 1));
        refuses(s, "needs a newer Swipely");
        publish(7, LIBRARY, ",\"api\":" + (Engine.API - 1));
        refuses(s, "too old for this Swipely");
        publish(7, LIBRARY, ",\"format\":2");
        refuses(s, "needs a newer Swipely");
        publish(7, LIBRARY, ",\"abi\":\"x86_64-windows\"");
        refuses(s, "another processor");
        publish(7, LIBRARY, ",\"kind\":\"another\"");
        refuses(s, "can't be read");
        publish(7, LIBRARY, ",\"size\":99999999999");
        refuses(s, "size");
        for (String bad : new String[] {",\"file\":\"../a\"", ",\"file\":\"\"", ",\"build\":-1", ",\"size\":\"x\"", ",\"version\":{}", ",\"version\":\"a\\\"\""}) {
            publish(7, LIBRARY, bad);
            refuses(s, "can't be read");
        }
        publish(7, LIBRARY, "");
        release.put("engine-7.so", "another one".getBytes(StandardCharsets.UTF_8));
        refuses(s, "larger");
        release.put("engine-7.so", "an enginE".getBytes(StandardCharsets.UTF_8));
        refuses(s, "damaged");
        release.put("engine-7.so", LIBRARY);
        byte[] text = release.get("engine.txt");
        text[text.length / 4] ^= 1;
        refuses(s, "signature");
        release.put("engine.txt", "{}\n".getBytes(StandardCharsets.UTF_8));
        refuses(s, "signature");
        check(s.installed() == null && !s.start(0, 0), "none of them is there");
        release.remove("engine.txt");
        try {
            s.update(AT, EngineUpdateReference::get, 1, n -> {});
            throw new AssertionError("no network");
        } catch (IOException e) {
            // The app says so.
        }
    }

    private static void counted() throws Exception {
        EngineStore s = store();
        publish(7, LIBRARY, "");
        s.update(AT, EngineUpdateReference::get, 1000, n -> {});
        for (int k = 0; k < EngineStore.MOST_UNSETTLED; k++) check(s.start(0, 0), "start " + k);
        check(!s.start(0, 0), "it never lasted");
        off(s, EngineUpdate.Off.NEVER_SETTLED, "Swipely kept stopping right after it started.");
        s.switchOn(3000);
        check(s.start(0, 2999), "an earlier crash is forgiven");
        s.settled(1000);
        check(s.installed().unsettled == 0, "it lasted");
        check(s.start(0, 0) && !s.start(0, 3001), "crashed on it");
        off(s, EngineUpdate.Off.CRASHED, "Swipely crashed while it ran.");
        check(!s.start(0, 0), "stays off");
        s.switchOn(4000);
        s.start(0, 0);
        s.notRun();
        check(s.start(0, 5000), "a crash on another engine isn't this one's");
        s.switchOff(EngineUpdate.Off.BY_USER, 999);
        check(s.installed().off == null, "another one's");
        s.switchOff(EngineUpdate.Off.BY_USER, 1000);
        off(s, EngineUpdate.Off.BY_USER, "You switched it off.");
        s.switchOn(6000);
        Files.writeString(s.library().toPath(), "an enginE");
        check(!s.start(0, 0), "changed since");
        off(s, EngineUpdate.Off.REFUSED, "It didn't pass the check.");
        // Its library didn't load, as it turns out a while after the start: the app's log hears of it then.
        s.switchOn(7000);
        List<String> log = new ArrayList<>();
        EngineUpdate.log = log::add;
        EngineUpdate.settle(s, s.installed(), true);
        check(log.isEmpty() && s.installed().off == null, "it loaded");
        EngineUpdate.settle(s, s.installed(), false);
        off(s, EngineUpdate.Off.NOT_LOADED, "Its library didn't load.");
        check(log.equals(List.of("engine 9.0.0 is off: its library didn't load")) && EngineUpdate.note().equals(log.get(0)), "told: " + log);

        // What an older app kept beside it goes too, but not the last build's number.
        File dir = s.library().getParentFile().getParentFile();
        Files.writeString(new File(dir, "state.json").toPath(), "{}");
        s.remove();
        check(s.installed() == null && List.of(dir.list()).equals(List.of("newest-build")), "removed: " + List.of(dir.list()));
    }

    private static void modes() {
        check(EngineUpdate.isCrash(4, 0) && EngineUpdate.isCrash(6, 0) && EngineUpdate.isCrash(2, 11), "crashes");
        check(!EngineUpdate.isCrash(2, 9) && !EngineUpdate.isCrash(3, 0) && !EngineUpdate.isCrash(10, 0), "killed, not crashed");
        check(Device.modeOf(true, true) == GelDot.BATTERY && Device.modeOf(false, true) == GelDot.PERFORMANCE, "power modes");
        check(Device.modeOf(false, false) == GelDot.NORMAL, "no mode set");
    }

    private static void off(EngineStore s, EngineUpdate.Off why, String text) {
        check(s.installed().off == why && s.installed().offText().equals(text), s.installed().off + ": " + s.installed().offText());
    }

    private static void refuses(EngineStore s, String why) throws Exception {
        try {
            s.update(AT, EngineUpdateReference::get, 5000, n -> {});
        } catch (EngineUpdate.Refused e) {
            check(e.getMessage().contains(why), e.getMessage() + ", not: " + why);
            return;
        }
        throw new AssertionError("taken: " + why);
    }

    private static EngineStore store() throws Exception {
        return new EngineStore(Files.createTempDirectory("engine-update").toFile(), key, "Swipely");
    }

    private static Path file(byte[] bytes) throws IOException { return Files.write(Files.createTempFile("engine", ".so"), bytes); }

    private static java.io.InputStream get(String address) throws IOException {
        byte[] b = release.get(address.substring(AT.length()));
        if (b == null) throw new IOException(address);
        return new ByteArrayInputStream(b);
    }

    /** Engine {@code build}, {@code more}'s fields after (so in place of) the plain ones. */
    private static void publish(int build, byte[] library, String more) throws Exception {
        String line = "{\"format\":1,\"build\":" + build + ",\"version\":\"9.0.0\",\"kind\":\"release\",\"ref\":\"v9\",\"commit\":\"abc\",\"api\":"
            + Engine.API + ",\"link\":4,\"abi\":\"arm64-v8a\",\"file\":\"engine-" + build + ".so\",\"size\":" + library.length + ",\"sha256\":\""
            + EngineStore.hash(file(library).toFile()) + "\",\"later\":true" + more + "}";
        Signature s = Signature.getInstance("SHA256withECDSA");
        s.initSign(keys.getPrivate());
        s.update(line.getBytes(StandardCharsets.UTF_8));
        release.put("engine.txt", (line + "\n" + Base64.getEncoder().encodeToString(s.sign()) + "\n").getBytes(StandardCharsets.UTF_8));
        release.put("engine-" + build + ".so", library);
    }

    private static void check(boolean ok, String what) {
        if (!ok) throw new AssertionError(what);
    }
}
