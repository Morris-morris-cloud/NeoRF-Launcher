// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'accounts.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$NeoRFAuthlibLoginView {





@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is NeoRFAuthlibLoginView);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'NeoRFAuthlibLoginView()';
}


}

/// @nodoc
class $NeoRFAuthlibLoginViewCopyWith<$Res>  {
$NeoRFAuthlibLoginViewCopyWith(NeoRFAuthlibLoginView _, $Res Function(NeoRFAuthlibLoginView) __);
}


/// Adds pattern-matching-related methods to [NeoRFAuthlibLoginView].
extension NeoRFAuthlibLoginViewPatterns on NeoRFAuthlibLoginView {
/// A variant of `map` that fallback to returning `orElse`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeMap<TResult extends Object?>({TResult Function( NeoRFAuthlibLoginView_LoggedIn value)?  loggedIn,TResult Function( NeoRFAuthlibLoginView_SelectProfile value)?  selectProfile,required TResult orElse(),}){
final _that = this;
switch (_that) {
case NeoRFAuthlibLoginView_LoggedIn() when loggedIn != null:
return loggedIn(_that);case NeoRFAuthlibLoginView_SelectProfile() when selectProfile != null:
return selectProfile(_that);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// Callbacks receives the raw object, upcasted.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case final Subclass2 value:
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult map<TResult extends Object?>({required TResult Function( NeoRFAuthlibLoginView_LoggedIn value)  loggedIn,required TResult Function( NeoRFAuthlibLoginView_SelectProfile value)  selectProfile,}){
final _that = this;
switch (_that) {
case NeoRFAuthlibLoginView_LoggedIn():
return loggedIn(_that);case NeoRFAuthlibLoginView_SelectProfile():
return selectProfile(_that);}
}
/// A variant of `map` that fallback to returning `null`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>({TResult? Function( NeoRFAuthlibLoginView_LoggedIn value)?  loggedIn,TResult? Function( NeoRFAuthlibLoginView_SelectProfile value)?  selectProfile,}){
final _that = this;
switch (_that) {
case NeoRFAuthlibLoginView_LoggedIn() when loggedIn != null:
return loggedIn(_that);case NeoRFAuthlibLoginView_SelectProfile() when selectProfile != null:
return selectProfile(_that);case _:
  return null;

}
}
/// A variant of `when` that fallback to an `orElse` callback.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>({TResult Function( NeoRFAccountView account)?  loggedIn,TResult Function( String selectionId,  NeoRFAuthServerView server,  List<NeoRFProfileView> profiles)?  selectProfile,required TResult orElse(),}) {final _that = this;
switch (_that) {
case NeoRFAuthlibLoginView_LoggedIn() when loggedIn != null:
return loggedIn(_that.account);case NeoRFAuthlibLoginView_SelectProfile() when selectProfile != null:
return selectProfile(_that.selectionId,_that.server,_that.profiles);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// As opposed to `map`, this offers destructuring.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case Subclass2(:final field2):
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult when<TResult extends Object?>({required TResult Function( NeoRFAccountView account)  loggedIn,required TResult Function( String selectionId,  NeoRFAuthServerView server,  List<NeoRFProfileView> profiles)  selectProfile,}) {final _that = this;
switch (_that) {
case NeoRFAuthlibLoginView_LoggedIn():
return loggedIn(_that.account);case NeoRFAuthlibLoginView_SelectProfile():
return selectProfile(_that.selectionId,_that.server,_that.profiles);}
}
/// A variant of `when` that fallback to returning `null`
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>({TResult? Function( NeoRFAccountView account)?  loggedIn,TResult? Function( String selectionId,  NeoRFAuthServerView server,  List<NeoRFProfileView> profiles)?  selectProfile,}) {final _that = this;
switch (_that) {
case NeoRFAuthlibLoginView_LoggedIn() when loggedIn != null:
return loggedIn(_that.account);case NeoRFAuthlibLoginView_SelectProfile() when selectProfile != null:
return selectProfile(_that.selectionId,_that.server,_that.profiles);case _:
  return null;

}
}

}

/// @nodoc


class NeoRFAuthlibLoginView_LoggedIn extends NeoRFAuthlibLoginView {
  const NeoRFAuthlibLoginView_LoggedIn({required this.account}): super._();
  

 final  NeoRFAccountView account;

/// Create a copy of NeoRFAuthlibLoginView
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$NeoRFAuthlibLoginView_LoggedInCopyWith<NeoRFAuthlibLoginView_LoggedIn> get copyWith => _$NeoRFAuthlibLoginView_LoggedInCopyWithImpl<NeoRFAuthlibLoginView_LoggedIn>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is NeoRFAuthlibLoginView_LoggedIn&&(identical(other.account, account) || other.account == account));
}


@override
int get hashCode {
    return Object.hash(runtimeType,account);
}

@override
String toString() {
    return 'NeoRFAuthlibLoginView.loggedIn(account: $account)';
}


}

/// @nodoc
abstract mixin class $NeoRFAuthlibLoginView_LoggedInCopyWith<$Res> implements $NeoRFAuthlibLoginViewCopyWith<$Res> {
  factory $NeoRFAuthlibLoginView_LoggedInCopyWith(NeoRFAuthlibLoginView_LoggedIn value, $Res Function(NeoRFAuthlibLoginView_LoggedIn) _then) = _$NeoRFAuthlibLoginView_LoggedInCopyWithImpl;
@useResult
$Res call({
 NeoRFAccountView account
});




}
/// @nodoc
class _$NeoRFAuthlibLoginView_LoggedInCopyWithImpl<$Res>
    implements $NeoRFAuthlibLoginView_LoggedInCopyWith<$Res> {
  _$NeoRFAuthlibLoginView_LoggedInCopyWithImpl(this._self, this._then);

  final NeoRFAuthlibLoginView_LoggedIn _self;
  final $Res Function(NeoRFAuthlibLoginView_LoggedIn) _then;

/// Create a copy of NeoRFAuthlibLoginView
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? account = null,}) {
  return _then(NeoRFAuthlibLoginView_LoggedIn(
account: null == account ? _self.account : account // ignore: cast_nullable_to_non_nullable
as NeoRFAccountView,
  ));
}


}

/// @nodoc


class NeoRFAuthlibLoginView_SelectProfile extends NeoRFAuthlibLoginView {
  const NeoRFAuthlibLoginView_SelectProfile({required this.selectionId, required this.server, required  List<NeoRFProfileView> profiles}): _profiles = profiles,super._();
  

 final  String selectionId;
 final  NeoRFAuthServerView server;
 final  List<NeoRFProfileView> _profiles;
 List<NeoRFProfileView> get profiles {
  if (_profiles is EqualUnmodifiableListView) return _profiles;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_profiles);
}


/// Create a copy of NeoRFAuthlibLoginView
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$NeoRFAuthlibLoginView_SelectProfileCopyWith<NeoRFAuthlibLoginView_SelectProfile> get copyWith => _$NeoRFAuthlibLoginView_SelectProfileCopyWithImpl<NeoRFAuthlibLoginView_SelectProfile>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is NeoRFAuthlibLoginView_SelectProfile&&(identical(other.selectionId, selectionId) || other.selectionId == selectionId)&&(identical(other.server, server) || other.server == server)&&const DeepCollectionEquality().equals(other.profiles, _profiles));
}


@override
int get hashCode {
    return Object.hash(runtimeType,selectionId,server,const DeepCollectionEquality().hash(_profiles));
}

@override
String toString() {
    return 'NeoRFAuthlibLoginView.selectProfile(selectionId: $selectionId, server: $server, profiles: $profiles)';
}


}

/// @nodoc
abstract mixin class $NeoRFAuthlibLoginView_SelectProfileCopyWith<$Res> implements $NeoRFAuthlibLoginViewCopyWith<$Res> {
  factory $NeoRFAuthlibLoginView_SelectProfileCopyWith(NeoRFAuthlibLoginView_SelectProfile value, $Res Function(NeoRFAuthlibLoginView_SelectProfile) _then) = _$NeoRFAuthlibLoginView_SelectProfileCopyWithImpl;
@useResult
$Res call({
 String selectionId, NeoRFAuthServerView server, List<NeoRFProfileView> profiles
});




}
/// @nodoc
class _$NeoRFAuthlibLoginView_SelectProfileCopyWithImpl<$Res>
    implements $NeoRFAuthlibLoginView_SelectProfileCopyWith<$Res> {
  _$NeoRFAuthlibLoginView_SelectProfileCopyWithImpl(this._self, this._then);

  final NeoRFAuthlibLoginView_SelectProfile _self;
  final $Res Function(NeoRFAuthlibLoginView_SelectProfile) _then;

/// Create a copy of NeoRFAuthlibLoginView
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? selectionId = null,Object? server = null,Object? profiles = null,}) {
  return _then(NeoRFAuthlibLoginView_SelectProfile(
selectionId: null == selectionId ? _self.selectionId : selectionId // ignore: cast_nullable_to_non_nullable
as String,server: null == server ? _self.server : server // ignore: cast_nullable_to_non_nullable
as NeoRFAuthServerView,profiles: null == profiles ? _self._profiles : profiles // ignore: cast_nullable_to_non_nullable
as List<NeoRFProfileView>,
  ));
}


}

// dart format on
