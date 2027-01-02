# VoiceLink Mobile

The first Android version of [VoiceLink](https://github.com/cryptypus/Voicelink), built with Expo and Kotlin. The released APK comes from [`android`](../android) instead.

- Use your phone as a microphone for your PC
- Listen to your PC on your phone
- Encrypted voice calls between phone and PC

Android does not allow a virtual microphone for other apps on the phone.

## Build

Needs JDK 17 and the Android SDK. Expo Go only shows a preview.

```bash
npm install
npx expo prebuild --platform android
npx expo run:android
```

Without Android Studio, build an APK in the cloud:

```bash
npx eas login
npm run eas:apk
```

## Connect to a PC

Set the codec to **PCM16** on the PC.

**Microphone**

1. PC: choose **Client (Receive)** and **CABLE Input**, set a passphrase, then **Start Receiver**.
2. Phone: choose **Simple**, then **Host (Send Mic)**. Enter the PC's IP and the same passphrase, then **Start Encrypted Stream**.

**Call**

1. PC: **P2P Call**, then **Start a Call**. Copy the invite link and code.
2. Phone: **P2P Call**, then **Join a Call**. Paste the link, enter the code, then **Join Call**.

## License

[MIT](../LICENSE)
