package android.media;

/** A compile-time stand-in for Android's own (not in the jar). */
public abstract class AudioDeviceCallback {
    public void onAudioDevicesAdded(AudioDeviceInfo[] added) {}
    public void onAudioDevicesRemoved(AudioDeviceInfo[] removed) {}
}
