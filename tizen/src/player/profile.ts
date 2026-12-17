// Geräteprofile für den Server: Was der Fernseher selbst abspielen kann,
// wird direkt gestreamt (beste Qualität, keine Serverlast), der Rest als HLS
// umgewandelt.

export interface ProfileOptions {
  /** Höchste Bitrate in Bit/s, 0 = automatisch. */
  maxBitrate: number;
  /** Fernseher (AVPlay) oder Browser beim Entwickeln. */
  tv: boolean;
  /** AV1 können Samsung-Geräte ab etwa Baujahr 2020/21. */
  av1?: boolean;
}

const TEXT_SUBS = ['srt', 'subrip', 'ass', 'ssa', 'vtt', 'webvtt', 'mov_text', 'ttml', 'sub', 'smi', 'microdvd'];
const IMAGE_SUBS = ['pgssub', 'pgs', 'dvdsub', 'dvbsub', 'vobsub', 'xsub'];

export function deviceProfile(o: ProfileOptions): Record<string, unknown> {
  const videoCodecs = o.tv
    ? ['h264', 'hevc', 'mpeg2video', 'mpeg4', 'vp8', 'vp9', 'vc1'].concat(o.av1 ? ['av1'] : [])
    : ['h264', 'vp8', 'vp9', 'av1'];
  // DTS und TrueHD spielen neuere Samsung-Geräte nicht ab: Ton wird dann umgewandelt.
  const audioCodecs = o.tv
    ? ['aac', 'mp3', 'ac3', 'eac3', 'flac', 'opus', 'vorbis', 'mp2', 'pcm_s16le', 'pcm_s24le', 'wmav2']
    : ['aac', 'mp3', 'opus', 'vorbis', 'flac'];
  const containers = o.tv ? 'mp4,m4v,mkv,mov,webm,ts,mpegts,m2ts,avi,asf,wmv,3gp' : 'mp4,m4v,webm,mkv';
  return {
    Name: o.tv ? 'JellyRust Tizen' : 'JellyRust Tizen (Browser)',
    MaxStreamingBitrate: o.maxBitrate || 120_000_000,
    MaxStaticBitrate: o.maxBitrate || 200_000_000,
    MusicStreamingTranscodingBitrate: 384_000,
    DirectPlayProfiles: [
      { Container: containers, Type: 'Video', VideoCodec: videoCodecs.join(','), AudioCodec: audioCodecs.join(',') },
    ],
    TranscodingProfiles: [
      {
        Container: 'ts',
        Type: 'Video',
        VideoCodec: 'h264',
        AudioCodec: o.tv ? 'aac,ac3,eac3' : 'aac',
        Context: 'Streaming',
        Protocol: 'hls',
        MaxAudioChannels: o.tv ? '6' : '2',
        MinSegments: 1,
        BreakOnNonKeyFrames: true,
      },
    ],
    ContainerProfiles: [],
    CodecProfiles: [
      {
        Type: 'Video',
        Codec: 'h264',
        Conditions: [
          { Condition: 'LessThanEqual', Property: 'VideoLevel', Value: '52', IsRequired: false },
          { Condition: 'LessThanEqual', Property: 'VideoBitDepth', Value: '8', IsRequired: false },
        ],
      },
      {
        Type: 'Video',
        Codec: 'hevc',
        Conditions: [{ Condition: 'LessThanEqual', Property: 'VideoLevel', Value: '183', IsRequired: false }],
      },
    ],
    SubtitleProfiles: [
      ...TEXT_SUBS.map((f) => ({ Format: f, Method: 'External' })),
      ...IMAGE_SUBS.map((f) => ({ Format: f, Method: 'Encode' })),
    ],
    ResponseProfiles: [{ Type: 'Video', Container: 'm4v', MimeType: 'video/mp4' }],
  };
}
