import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:volna_stream/backend.dart';
import 'package:volna_stream/main.dart';
import 'package:volna_stream/model.dart';
import 'package:volna_stream/player.dart';
import 'package:volna_stream/ui/details.dart';
import 'package:volna_stream/ui/library.dart';

const hash = '0123456789012345678901234567890123456789';
const link = 'magnet:?xt=urn:btih:$hash&dn=Home+video';

Map<String, dynamic> film(int id, String title, {int votes = 120}) => <String, dynamic>{
      'kind': 'movie', 'id': id, 'title': title, 'original': null, 'date': '2024-03-01',
      'rating': 7.25, 'votes': votes, 'genres': <dynamic>['Drama'], 'poster': null,
    };

Map<String, dynamic> manifest(String id, [String version = '1.0.0']) => <String, dynamic>{
      'id': id, 'name': 'The $id', 'version': version, 'description': 'What $id does.', 'author': 'Someone',
      'provides': <dynamic>['magnets'], 'hosts': <dynamic>['$id.test'],
    };

Map<String, dynamic> addon(String id, {bool enabled = true, String? source}) =>
    <String, dynamic>{'id': id, 'manifest': manifest(id), 'enabled': enabled, 'source': source, 'problem': null};

class FakeBackend implements Backend {
  var addons = [addon('finder')];
  /// Answers `magnets` for one addon; the others give the usual list.
  final finds = <String, List<dynamic>>{};
  var videos = 2;
  final calls = <String>[];
  final sent = <String, Map<String, Object?>>{};
  var torrentState = 'live';
  var present = false;
  /// Bytes of the files selected for download.
  var wanted = 0;
  var keyed = true;
  var offline = false;
  Object? saved = {
    'recent': ['earlier'],
    'sections': [
      {'id': 'tv:18', 'name': 'Drama', 'sub': true},
    ],
  };

  Map<String, dynamic> _torrent() => <String, dynamic>{
        'torrent': 4,
        'hash': 'abc',
        'files': [
          <String, dynamic>{'index': 1, 'name': 'part 1.mp4', 'size': 100},
          if (videos > 1) <String, dynamic>{'index': 2, 'name': 'part 2.mp4', 'size': 200},
        ],
      };

  @override
  Future<dynamic> call(String command, [Map<String, Object?> args = const {}]) async {
    calls.add(command);
    sent[command] = args;
    switch (command) {
      case 'addons':
        return addons;
      case 'enable_addon':
        addons = [for (final a in addons) a['id'] == args['addon'] ? {...a, 'enabled': args['enabled']} : a];
        return null;
      case 'remove_addon':
        addons = [for (final a in addons) if (a['id'] != args['addon']) a];
        return null;
      case 'read_addon':
        if (args['source'] == 'https://a.test/finder.volna') return manifest('finder');
        throw BackendError('That is not an addon package');
      case 'install_addon':
        addons = [for (final a in addons) if (a['id'] != args['addon']) a, addon(args['addon']! as String, source: 'https://a.test/finder.volna')];
        return null;
      case 'stream_url':
        throw BackendError('no player in tests');
      case 'has_key':
        return keyed;
      case 'save_key':
        if (args['key'] != 'good') throw BackendError('TMDB refused the API key.');
        keyed = true;
        return null;
      case 'add_magnet' || 'add_file':
        present = true;
        wanted = 0;
        return _torrent();
      case 'files':
        return _torrent();
      case 'download':
        wanted = 300;
        torrentState = 'live';
        return null;
      case 'set_paused':
        torrentState = 'paused';
        return null;
      case 'remove':
        present = false;
        return null;
      case 'lookup':
        return present ? 4 : null;
      case 'progress':
        if (!present) throw BackendError('unknown torrent');
        return <String, dynamic>{'done': 0, 'total': wanted, 'state': torrentState, 'error': null, 'down_speed': 0, 'peers': 0, 'found': 0};
      case 'load_settings':
        return saved;
      case 'save_settings':
        saved = args['settings'];
        return null;
      case 'search':
        return <String, dynamic>{
          'next': null,
          // Listed twice, as overlapping pages can.
          'items': [film(1, 'Sample film'), film(2, 'Unrated film', votes: 0), film(1, 'Sample film')],
        };
      case 'identify':
        if (offline) throw BackendError('TMDB could not be reached');
        if (args['torrent'] == 0) return null;
        return <String, dynamic>{'item': <String, dynamic>{...film(7, 'Sample series'), 'kind': 'tv'}, 'season': 2, 'episode': 3};
      case 'magnets':
        if (finds[args['addon']] != null) return finds[args['addon']];
        if (offline) throw BackendError('Torrentio could not be reached');
        return <dynamic>[
          <String, dynamic>{
            'hash': hash, 'title': 'Home video', 'filename': 'part 1.mp4', 'file': 1,
            'quality': '1080p', 'seeders': 1, 'size': 100, 'magnet': link,
          },
        ];
      case 'title':
        return <String, dynamic>{
          'imdb': 'tt0000001',
          'item': <String, dynamic>{...film(args['id']! as int, args['kind'] == 'tv' ? 'Sample series' : 'Sample film'), 'kind': args['kind']},
          'tagline': '', 'overview': 'What it is about.', 'runtime': 125, 'seasons': <dynamic>[], 'episodes': 0,
          'makers': <dynamic>['Someone'], 'cast': <dynamic>[], 'backdrop': null, 'shots': <dynamic>[],
        };
      case 'downloads':
        return <String, dynamic>{
          'folder': 'C:\\Sample',
          'items': [
            <String, dynamic>{'torrent': 0, 'hash': 'f00', 'name': 'Sample download', 'state': 'paused', 'error': null, 'done': 5, 'total': 10, 'uploaded': 0, 'down_speed': 0, 'up_speed': 0},
            if (present)
              <String, dynamic>{'torrent': 4, 'hash': 'abc', 'name': 'Sample.Series.S02E03', 'state': torrentState, 'error': null, 'done': 0, 'total': wanted, 'uploaded': 0, 'down_speed': 0, 'up_speed': 0},
          ],
        };
      default:
        throw BackendError('unexpected $command');
    }
  }
}

class SeriesBackend extends FakeBackend {
  @override
  Future<dynamic> call(String command, [Map<String, Object?> args = const {}]) async {
    final answer = await super.call(command, args);
    if (command != 'title') return answer;
    return <String, dynamic>{
      ...answer as Map<String, dynamic>,
      'imdb': 'tt0000007',
      'item': <String, dynamic>{...film(7, 'A series'), 'kind': 'tv'},
      'seasons': <dynamic>[
        <String, dynamic>{'number': 0, 'name': 'Specials', 'episodes': 2, 'date': ''},
        <String, dynamic>{'number': 1, 'name': 'Season 1', 'episodes': 8, 'date': ''},
      ],
    };
  }
}

void main() {
  test('says what a download is waiting for', () {
    Transfer transfer(Map<String, dynamic> changes) => Transfer(0, <String, dynamic>{
          'done': 0, 'total': 2097152, 'state': 'live', 'error': null, 'down_speed': 0, 'peers': 0, 'found': 0, ...changes,
        });
    expect(transfer({}).line, 'Looking for peers');
    expect(transfer({'found': 7}).supply, 'Connecting to peers (7 found)');
    expect(transfer({'done': 1048576, 'peers': 3, 'found': 7, 'down_speed': 524288}).line, 'Downloaded 1.0 MB of 2.0 MB · 3 of 7 peers · 512.0 KB/s');
    expect(transfer({'state': 'paused'}).supply, 'Download paused');
    expect(transfer({'done': 2097152}).line, 'Downloaded 2.0 MB of 2.0 MB');
    expect(transfer({'total': 0}).line, '');
  });

  test('describes a title', () {
    final item = Item(film(1, 'Sample film'));
    expect((item.key, item.score), ('movie:1', '★ 7.3'));
    expect(item.headline, ['Movie', '2024']);
    expect(Item(film(2, 'New', votes: 0)).score, 'Not rated');
    expect(formatDate(item.date), '01.03.2024');
    expect(formatDate(''), '');
    expect(Section({'id': 'tv:18', 'name': 'Drama', 'sub': true}).label, 'Drama · Series');
    expect(Section({'id': 'movie', 'name': 'Movies', 'sub': false}).label, 'Movies');
    expect(magnetName(link), 'Home video');
    expect(magnetName('magnet:?xt=urn:btih:ab'), 'Unnamed torrent');
  });

  test('asks for a key before searching', () async {
    final backend = FakeBackend()..keyed = false;
    final model = AppModel(backend: backend, player: PlayerModel());
    await model.start();
    await model.search();
    expect(model.status, contains('TMDB API key'));
    expect(backend.calls, isNot(contains('search')));
    await expectLater(model.saveKey('bad'), throwsA(isA<BackendError>()));
    expect(model.hasKey, false);
    await model.saveKey('good');
    await Future<void>.delayed(Duration.zero);
    expect((model.hasKey, model.results.length), (true, 0));
    await model.search();
    expect(model.results.length, 2);
    model.dispose();
  });

  test('lists magnets by episode, and says when it cannot', () async {
    final backend = SeriesBackend();
    final model = AppModel(backend: backend, player: PlayerModel());
    await model.start();
    await model.select(Item(<String, dynamic>{...film(7, 'A series'), 'kind': 'tv'}));
    await Future<void>.delayed(Duration.zero);
    expect((model.season, model.episode), (1, 1), reason: 'specials are not where a series starts');
    expect(backend.sent['magnets'], {
      'addon': 'finder',
      'title': {'kind': 'tv', 'imdb': 'tt0000007', 'tmdb': 7, 'title': 'A series', 'original': 'A series', 'year': 2024, 'season': 1, 'episode': 1},
    });
    model.chooseEpisode(3);
    await Future<void>.delayed(Duration.zero);
    expect((backend.sent['magnets']!['title']! as Map)['episode'], 3);
    await model.choose(model.offers!.single);
    expect(model.isChosen(model.offers!.single), true);

    // Opened again, the series is at the chosen episode.
    model.closeDetails();
    await model.select(Item(<String, dynamic>{...film(7, 'A series'), 'kind': 'tv'}));
    await Future<void>.delayed(Duration.zero);
    expect((model.season, model.episode), (1, 3));

    backend.offline = true;
    await model.findOffers();
    expect((model.offers, model.offersFailed, model.offersNote), (null, true, 'Torrentio could not be reached'));
    model.dispose();
  });

  test('lists what several addons find, and goes on without one that fails', () async {
    Map<String, dynamic> offer(String hash, int? seeders) => <String, dynamic>{
          'hash': hash, 'title': hash, 'filename': null, 'file': null, 'quality': '', 'seeders': seeders, 'size': null, 'magnet': 'magnet:?xt=urn:btih:$hash',
        };
    final backend = FakeBackend();
    backend.addons.addAll([addon('other'), addon('off', enabled: false)]);
    backend.finds['finder'] = <dynamic>[offer('a', 5), offer('b', null)];
    backend.finds['other'] = <dynamic>[offer('c', 9), offer('a', 5)];
    final model = AppModel(backend: backend, player: PlayerModel());
    await model.start();
    await model.search();
    await model.select(model.results.first);
    await Future<void>.delayed(Duration.zero);
    expect([for (final o in model.offers!) o.hash], ['c', 'a', 'b']);

    backend.finds.remove('other');
    backend.offline = true;
    await model.findOffers();
    expect([for (final o in model.offers!) o.hash], ['a', 'b']);
    expect((model.offersFailed, model.offersNote), (true, 'The other: Torrentio could not be reached'));

    for (final finder in model.finders) {
      await model.enableAddon(finder, false);
    }
    await Future<void>.delayed(Duration.zero);
    expect((model.offers, model.offersNote), (null, 'No addon that finds magnets is on.'));
    model.dispose();
  });

  test('finds what a torrent holds, and takes the user\'s word over it', () async {
    final backend = FakeBackend()..keyed = false;
    final model = AppModel(backend: backend, player: PlayerModel());
    await model.start();
    Future<void> settle() => Future<void>.delayed(const Duration(milliseconds: 1));
    await settle();
    expect(backend.calls, isNot(contains('identify')), reason: 'not without a key');
    expect(backend.calls, isNot(contains('search')), reason: 'the app opens with the library');
    expect(model.library!.single.item.known, false);

    // A torrent added opens beside the library by its name, and as its title once that is found.
    await model.addMagnet(link);
    await settle();
    expect((model.selected!.title, model.torrent, model.files!.files.length), ('Sample.Series.S02E03', 4, 2));
    await model.saveKey('good');
    await settle();
    final entry = model.library!.first;
    expect((entry.item.key, entry.part), ('tv:7', 'S02E03'));
    expect((model.selected!.key, model.torrent), ('tv:7', 4));
    expect(((backend.saved! as Map)['library'] as Map)['abc'], {'item': isA<Map>(), 'season': 2, 'episode': 3});
    expect(model.library!.last.item.known, false, reason: 'nothing was found for the other');

    // Neither is asked about again.
    backend.calls.clear();
    await model.refreshLibrary();
    await settle();
    expect(backend.calls, isNot(contains('identify')));

    // Corrected, the panel follows; so it does when the user says it is no title at all.
    model.setTitle(entry, (await model.findTitles('sample')).first);
    await settle();
    expect((model.selected!.key, model.library!.first.item.key, model.torrent), ('movie:1', 'movie:1', 4));
    model.setTitle(model.library!.first, null);
    await settle();
    expect((model.selected!.known, model.torrent), (false, 4));
    expect(((backend.saved! as Map)['torrents'] as Map).containsValue('abc'), false);
    await model.stopDownload();
    expect(model.selected, null);
    model.dispose();
  });

  test('asks again later when a torrent could not be looked up', () async {
    final backend = FakeBackend()..offline = true;
    final model = AppModel(backend: backend, player: PlayerModel());
    await model.start();
    await Future<void>.delayed(Duration.zero);
    await model.refreshLibrary();
    await Future<void>.delayed(Duration.zero);
    expect(backend.calls.where((c) => c == 'identify').length, 1, reason: 'not at once');
    expect((backend.saved! as Map)['library'], null);
    backend.offline = false;
    await model.saveKey('good');
    await Future<void>.delayed(Duration.zero);
    expect(((backend.saved! as Map)['library'] as Map).keys, ['f00']);
    model.dispose();
  });

  testWidgets('without addons, keeps a library and plays torrents', (tester) async {
    tester.view.physicalSize = const Size(1400, 1000);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    final backend = FakeBackend()..addons = [];
    final model = AppModel(backend: backend, player: PlayerModel());
    await tester.pumpWidget(VolnaStream(model));
    await model.start();
    await tester.pumpAndSettle();
    expect(find.text('Open torrent file'), findsOneWidget);
    expect(find.text('Sample download'), findsOneWidget);
    expect(backend.calls, isNot(contains('magnets')));

    // A single video starts by itself; what goes wrong is told here.
    backend.videos = 1;
    expect(await model.addFile('C:\\one.torrent'), null);
    expect(backend.sent['add_file'], {'path': 'C:\\one.torrent'});
    expect(backend.sent['stream_url'], {'torrent': 4, 'file': 1});
    await tester.pumpAndSettle();
    expect(find.text('no player in tests'), findsOneWidget);
    expect(find.text('Series · 2024 · S02E03'), findsOneWidget);
    expect(find.text('Not this title?'), findsOneWidget);
    expect(find.text('Magnets'), findsNothing, reason: 'no addon lists any');

    // Named when the app is started, a link opens the same way.
    backend.videos = 2;
    backend.sent.remove('stream_url');
    await model.openAtStart(link);
    expect(backend.sent['add_magnet'], {'magnet': link});
    expect((backend.sent['stream_url'], model.torrentNote), (null, ''));

    // The other is given its title by hand.
    await tester.tap(find.text('Sample download'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Find its title'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Find'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Unrated film'));
    await tester.pumpAndSettle();
    expect((model.selected!.key, model.torrent), ('movie:2', 0));

    await tester.tap(find.byTooltip('Addons'));
    await tester.pumpAndSettle();
    expect(find.textContaining('None installed'), findsOneWidget);
    Future<void> install(String link) async {
      await tester.enterText(find.byType(TextField).last, link);
      await tester.tap(find.text('Install'));
      await tester.pumpAndSettle();
    }

    await install('https://a.test/page');
    expect(find.text('That is not an addon package'), findsOneWidget);
    await install('https://a.test/finder.volna');
    expect(find.textContaining('not an addon package'), findsNothing);
    expect(find.textContaining('finder.test'), findsOneWidget, reason: 'told before it is installed');
    await tester.tap(find.text('Cancel'));
    await tester.pumpAndSettle();
    expect(backend.calls, isNot(contains('install_addon')));
    await install('https://a.test/finder.volna');
    await tester.tap(find.widgetWithText(FilledButton, 'Install'));
    await tester.pumpAndSettle();
    expect(find.text('What finder does.'), findsOneWidget);
    await tester.tap(find.text('Update'));
    await tester.pumpAndSettle();
    expect(find.text('Replace The finder?'), findsOneWidget);
    await tester.tap(find.text('Replace'));
    await tester.pumpAndSettle();
    await tester.tap(find.byType(Switch));
    await tester.pumpAndSettle();
    expect((model.addons.length, model.finders.length), (1, 0));
    await tester.tap(find.text('Remove'));
    await tester.pump();
    await tester.tap(find.textContaining('Confirm'));
    await tester.pumpAndSettle();
    expect(model.addons, isEmpty);
    await tester.tap(find.byTooltip('Addons'));
    await tester.pumpAndSettle();
    expect(find.text('Open torrent file'), findsOneWidget, reason: 'back at the library');
    expect(tester.takeException(), isNull);

    await tester.pumpWidget(const SizedBox());
    model.dispose();
  });

  testWidgets('searches, gives a title a listed magnet and opens downloads', (tester) async {
    // Tall enough for the whole panel to be built.
    tester.view.physicalSize = const Size(900, 1400);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    final backend = FakeBackend();
    final model = AppModel(backend: backend, player: PlayerModel());
    await tester.pumpWidget(VolnaStream(model));
    await model.start();
    await tester.pumpAndSettle();
    await tester.tap(find.text('All sections'));
    await tester.pumpAndSettle();
    expect(find.text('Sample film'), findsOneWidget);
    expect(find.text('2 titles'), findsOneWidget);
    expect(find.text('Drama · Series'), findsOneWidget);
    expect(find.text('earlier'), findsOneWidget);
    expect(find.byType(NoDetails), findsOneWidget, reason: 'the panel keeps its place');
    expect(tester.takeException(), isNull);

    await tester.enterText(find.byType(TextField).first, 'fresh');
    await tester.tap(find.text('Search'));
    await tester.pumpAndSettle();
    expect((backend.saved! as Map)['recent'], ['fresh', 'earlier']);

    await tester.ensureVisible(find.text('Sample film'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Sample film'));
    await tester.pumpAndSettle();

    Finder inPanel(Finder what) => find.descendant(of: find.byType(Details), matching: what);
    Future<void> press(Finder what) async {
      await tester.ensureVisible(what);
      await tester.pumpAndSettle();
      await tester.tap(what);
      await tester.pumpAndSettle();
    }

    expect(inPanel(find.text('What it is about.')), findsOneWidget);
    expect(inPanel(find.textContaining('2h 5m')), findsOneWidget);
    expect(find.byTooltip('Watch'), findsNothing, reason: 'nothing to watch without a magnet link');
    expect((model.canStart, model.canPause, model.canStop), (false, false, false));

    // Put in the library, it is there without a torrent, and remembered.
    await press(inPanel(find.text('Add to library')));
    expect(((backend.saved! as Map)['later'] as List).single['id'], 1);
    await press(find.text('Library'));
    expect(find.descendant(of: find.byType(PosterCard), matching: find.text('Sample film')), findsOneWidget);
    expect(find.byType(PosterCard), findsNWidgets(2));
    await press(inPanel(find.text('In library')));
    expect((backend.saved! as Map)['later'], isEmpty);
    expect(find.byType(PosterCard), findsOneWidget);
    await press(find.text('All sections'));
    await press(find.text('Sample film'));

    expect(backend.sent['magnets']!['title'], containsPair('season', null));
    expect(inPanel(find.byType(TextField)), findsNothing);
    expect(inPanel(find.text('1080p · 1 seeder · 100 B')), findsOneWidget);
    expect(backend.calls, isNot(contains('add_magnet')));

    await press(inPanel(find.text('Home video')));
    expect(backend.sent['add_magnet'], {'magnet': link});
    expect(inPanel(find.text('Remove magnet')), findsOneWidget);
    expect(find.byTooltip('Watch', skipOffstage: false), findsOneWidget);
    expect((backend.saved! as Map)['magnets'], {'movie:1': link});
    expect((backend.saved! as Map)['torrents'], {'movie:1': 'abc'});
    expect((backend.saved! as Map)['picks'], {
      'movie:1': {'file': 1, 'season': null, 'episode': 1},
    });
    expect(backend.calls, isNot(contains('download')), reason: 'nothing downloads until asked');

    await press(find.text('Start'));
    expect(backend.sent['download'], {'torrent': 4, 'files': [1, 2]});
    expect((model.canStart, model.canPause, model.canStop), (false, true, true));

    await press(find.text('Pause'));
    expect(backend.sent['set_paused'], {'torrent': 4, 'paused': true});
    expect(model.playbackLine, contains('Download paused'));
    expect((model.canStart, model.canPause), (true, false));

    // Selected again later, the torrent is found without adding the link again.
    backend.calls.clear();
    model.closeDetails();
    await tester.pumpAndSettle();
    await press(find.text('Sample film'));
    expect(model.torrent, 4);
    expect(backend.calls, isNot(contains('add_magnet')));

    await tester.ensureVisible(find.text('Stop'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Stop'));
    await tester.pump();
    expect(backend.calls, isNot(contains('remove')), reason: 'deleting takes a second press');
    await tester.tap(find.text('Delete?'));
    await tester.pumpAndSettle();
    expect(backend.sent['remove'], {'torrent': 4, 'deleteFiles': true});
    expect((model.torrent, model.canStop, model.playbackLine), (null, false, ''));

    // The link stays, so Start brings the torrent back.
    await press(find.text('Start'));
    expect(backend.sent['add_magnet'], {'magnet': link});
    await press(inPanel(find.text('Remove magnet')));
    expect((model.magnet, model.canStart), (null, false));
    expect((backend.saved! as Map)['magnets'], isEmpty);
    backend.calls.clear();
    expect(tester.takeException(), isNull);

    await tester.tap(find.byTooltip('Torrents'));
    await tester.pump();
    await tester.pump();
    expect(find.text('Sample download'), findsOneWidget);
    await tester.enterText(find.byType(TextField).last, link);
    await tester.tap(find.text('Add magnet'));
    await tester.pump();
    await tester.pump();
    expect(backend.sent['add_magnet'], {'magnet': link});
    await tester.tap(find.text('Delete files').first);
    await tester.pump();
    expect(find.text('Confirm: delete for good'), findsOneWidget);
    expect(backend.calls, isNot(contains('remove')));

    await tester.pumpWidget(const SizedBox());
    model.dispose();
  });
}
