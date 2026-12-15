set -e
APK=$(ls target/android-artifacts/release/apk/*.apk | head -1)
BT=$(dirname "$(find / -name apksigner -type f 2>/dev/null | head -1)")
if [ -n "$KEYSTORE_B64" ]; then
  echo "$KEYSTORE_B64" | base64 -d > /tmp/my.keystore
  PASS=hollowkey
  echo "Signing with the permanent key"
else
  keytool -genkeypair -keystore /tmp/my.keystore -storepass android -keypass android -alias key -keyalg RSA -keysize 2048 -validity 10000 -dname "CN=Hollow"
  PASS=android
  echo "WARNING: no permanent key found, using a temporary one"
fi
$BT/zipalign -f -p 4 "$APK" /tmp/aligned.apk
rm "$APK"
$BT/apksigner sign --ks /tmp/my.keystore --ks-pass pass:$PASS --key-pass pass:$PASS --out target/android-artifacts/release/apk/hollow.apk /tmp/aligned.apk