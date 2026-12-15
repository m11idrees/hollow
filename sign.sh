set -e
APK=$(ls target/android-artifacts/release/apk/*.apk | head -1)
BT=$(dirname "$(find / -name apksigner -type f 2>/dev/null | head -1)")
keytool -genkeypair -keystore /tmp/my.keystore -storepass android -keypass android -alias key -keyalg RSA -keysize 2048 -validity 10000 -dname "CN=Hollow"
$BT/zipalign -f -p 4 "$APK" /tmp/aligned.apk
rm "$APK"
$BT/apksigner sign --ks /tmp/my.keystore --ks-pass pass:android --key-pass pass:android --out target/android-artifacts/release/apk/hollow.apk /tmp/aligned.apk