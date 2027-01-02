package android.media;

import java.util.List;

/** A compile-time stand-in for Android's own (not in the jar). */
public class AudioManager {
    public List<AudioDeviceInfo> getAudioDevicesForAttributes(AudioAttributes of) { return null; }
    public void registerAudioDeviceCallback(AudioDeviceCallback callback, android.os.Handler on) {}
    public void unregisterAudioDeviceCallback(AudioDeviceCallback callback) {}
}
